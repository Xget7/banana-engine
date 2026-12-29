use glam::Mat3;
use rapier3d::prelude::{
    GenericJoint, ImpulseJointHandle, JointAxesMask, PhysicsWorld, Pose, RigidBody,
    RigidBodyHandle, Rotation, Vector,
};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::Physics;
use crate::contacts::{BY_MASS, Speeds};

const TURNS_SLOWER: f32 = 20.0;
const APART: f32 = 1e-3;
const SETTLED: f32 = 1e-5;
const SWEEPS: usize = 512;
const LINEAR_STEP: f32 = 0.375;
const ANGULAR_STEP: f32 = 0.052;
const FEWEST_STEPS: f32 = 256.0;
const LINEAR: [JointAxesMask; 3] = [
    JointAxesMask::LIN_X,
    JointAxesMask::LIN_Y,
    JointAxesMask::LIN_Z,
];
const LEVEL: JointAxesMask = JointAxesMask::ANG_Y.union(JointAxesMask::ANG_Z);

struct Held {
    handle: RigidBodyHandle,
    pose: Pose,
    com: Vector,
    slide: f32,
    turn: Vector,
    axes: Rotation,
}

struct Tie<'a> {
    ends: [usize; 2],
    joint: &'a GenericJoint,
}

fn cross_matrix(v: Vector) -> Mat3 {
    Mat3::from_cols(v.cross(Vector::X), v.cross(Vector::Y), v.cross(Vector::Z)).transpose()
}

fn at_most(error: Vector, step: f32) -> Vector {
    error.clamp_length_max(step.max(error.length() / FEWEST_STEPS))
}

impl Held {
    fn new(handle: RigidBodyHandle, body: &RigidBody) -> Self {
        let local = &body.mass_properties().local_mprops;
        let mass = body.mass();
        let slide = if body.is_dynamic() && mass > 0.0 {
            mass.powf(BY_MASS)
        } else {
            0.0
        };
        Self {
            handle,
            pose: *body.position(),
            com: local.local_com,
            slide,
            turn: local.inv_principal_inertia * (slide * mass / TURNS_SLOWER),
            axes: local.principal_inertia_local_frame,
        }
    }

    fn turning(&self) -> Mat3 {
        let axes = Mat3::from_quat(self.pose.rotation * self.axes);
        axes * Mat3::from_diagonal(self.turn) * axes.transpose()
    }

    fn center(&self) -> Vector {
        self.pose * self.com
    }

    fn shift(&mut self, by: Vector, turn: Vector) {
        let center = self.center() + by;
        let rotation = (Rotation::from_scaled_axis(turn) * self.pose.rotation).normalize();
        self.pose = Pose::from_parts(center - rotation * self.com, rotation);
    }
}

impl Tie<'_> {
    fn frames(&self, bodies: &[Held]) -> [Pose; 2] {
        let [a, b] = self.ends.map(|end| bodies[end].pose);
        [a * self.joint.local_frame1, b * self.joint.local_frame2]
    }

    fn gap(&self, [first, second]: [Pose; 2]) -> Vector {
        let between = first.rotation.inverse() * (second.translation - first.translation);
        Vector::from_array(std::array::from_fn(|k| {
            if self.joint.locked_axes.contains(LINEAR[k]) {
                between[k]
            } else {
                0.0
            }
        }))
    }

    fn twist(&self, [first, second]: [Pose; 2]) -> Vector {
        let locked = self.joint.locked_axes & JointAxesMask::ANG_AXES;
        let turn = if locked == JointAxesMask::ANG_AXES {
            second.rotation * first.rotation.inverse()
        } else if locked == LEVEL {
            Rotation::from_rotation_arc(first.rotation * Vector::X, second.rotation * Vector::X)
        } else {
            return Vector::ZERO;
        };
        let turn = if turn.w < 0.0 { -turn } else { turn };
        turn.to_scaled_axis()
    }

    fn off(&self, bodies: &[Held]) -> f32 {
        let frames = self.frames(bodies);
        self.gap(frames).length().max(self.twist(frames).length())
    }

    fn straighten(&self, bodies: &mut [Held]) {
        let twist = at_most(self.twist(self.frames(bodies)), ANGULAR_STEP);
        if twist == Vector::ZERO {
            return;
        }
        let [first, second] = self.ends.map(|end| bodies[end].turning());
        let push = (first + second).inverse() * twist;
        if push.is_finite() {
            bodies[self.ends[0]].shift(Vector::ZERO, first * push);
            bodies[self.ends[1]].shift(Vector::ZERO, -(second * push));
        }
    }

    fn close(&self, bodies: &mut [Held]) {
        let frames = self.frames(bodies);
        let gap = at_most(self.gap(frames), LINEAR_STEP);
        if gap == Vector::ZERO {
            return;
        }
        let axes = Mat3::from_quat(frames[0].rotation);
        let arms = [0, 1].map(|side| frames[side].translation - bodies[self.ends[side]].center());
        let turning = self.ends.map(|end| bodies[end].turning());
        let mut give = Mat3::ZERO;
        for side in 0..2 {
            let across = cross_matrix(arms[side]);
            give += Mat3::from_diagonal(Vector::splat(bodies[self.ends[side]].slide))
                + across * turning[side] * across.transpose();
        }
        let mut give = axes.transpose() * give * axes;
        for k in (0..3).filter(|&k| !self.joint.locked_axes.contains(LINEAR[k])) {
            for other in 0..3 {
                give.col_mut(k)[other] = 0.0;
                give.col_mut(other)[k] = 0.0;
            }
            give.col_mut(k)[k] = 1.0;
        }
        let push = axes * (give.inverse() * gap);
        if !push.is_finite() {
            return;
        }
        for (side, push) in [push, -push].into_iter().enumerate() {
            let body = &mut bodies[self.ends[side]];
            body.shift(push * body.slide, turning[side] * arms[side].cross(push));
        }
    }
}

#[derive(Default)]
struct Linkage<'a> {
    bodies: Vec<Held>,
    index: FxHashMap<RigidBodyHandle, usize>,
    ties: Vec<Tie<'a>>,
    seen: FxHashSet<ImpulseJointHandle>,
}

impl<'a> Linkage<'a> {
    fn place(&mut self, world: &PhysicsWorld, handle: RigidBodyHandle) -> usize {
        *self.index.entry(handle).or_insert_with(|| {
            self.bodies.push(Held::new(handle, &world.bodies[handle]));
            self.bodies.len() - 1
        })
    }

    fn follow(&mut self, world: &'a PhysicsWorld, handle: RigidBodyHandle) {
        for (first, second, id, joint) in world.impulse_joints.attached_enabled_joints(handle) {
            if !joint.data.locked_axes.is_empty() && self.seen.insert(id) {
                let ends = [first, second].map(|end| self.place(world, end));
                let joint = &joint.data;
                self.ties.push(Tie { ends, joint });
            }
        }
    }

    fn settle(&mut self) {
        for _ in 0..SWEEPS {
            for tie in &self.ties {
                tie.straighten(&mut self.bodies);
                tie.close(&mut self.bodies);
            }
            if self.widest() < SETTLED {
                break;
            }
        }
    }

    fn widest(&self) -> f32 {
        let gaps = self.ties.iter().map(|tie| tie.off(&self.bodies));
        gaps.fold(0.0, f32::max)
    }
}

impl Physics {
    pub(crate) fn snap_joints(&mut self, placed: &Speeds) {
        if placed.is_empty() && self.rehung.is_empty() {
            return;
        }
        let rehung = std::mem::take(&mut self.rehung);
        let mut linkage = Linkage::default();
        for &handle in placed.keys().chain(&rehung) {
            linkage.follow(&self.world, handle);
        }
        if linkage.widest() < APART {
            return;
        }
        let mut reached = 0;
        while let Some(held) = linkage.bodies.get(reached) {
            if held.slide > 0.0 {
                linkage.follow(&self.world, held.handle);
            }
            reached += 1;
        }
        linkage.settle();
        for held in linkage.bodies.into_iter().filter(|held| held.slide > 0.0) {
            let body = &mut self.world.bodies[held.handle];
            if *body.position() != held.pose {
                body.set_position(held.pose, true);
                if let Some(at) = self.placed_at.get_mut(&held.handle) {
                    *at = held.pose;
                }
            }
        }
    }
}
