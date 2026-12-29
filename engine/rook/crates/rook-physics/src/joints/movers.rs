//! Movers: instances that push an assembly with forces each 240 Hz step.
//! The legacy BodyMovers act on the assembly of the part they're parented
//! to; VectorForce, Torque, SpringConstraint, AlignPosition,
//! AlignOrientation, LinearVelocity, AngularVelocity, LineForce and
//! TorsionSpringConstraint act through attachments.
//! What Studio showed of each is in `docs/behavior/physics/movers.md`.

use rustc_hash::FxHashMap;

use glam::{Mat3, Quat, Vec2, Vec3};
use rapier3d::prelude::*;
use rook_dom::{Dom, InstanceId};
use rook_types::CFrame;

use crate::convert::cframe_of;
use crate::joints::constraints::{attachment, attachments};

pub(crate) fn is_mover(class: &str) -> bool {
    acts_through_attachments(class)
        || matches!(
            class,
            "BodyForce"
                | "BodyThrust"
                | "BodyVelocity"
                | "BodyAngularVelocity"
                | "BodyPosition"
                | "BodyGyro"
                | "RocketPropulsion"
        )
}

fn acts_through_attachments(class: &str) -> bool {
    matches!(
        class,
        "VectorForce"
            | "Torque"
            | "SpringConstraint"
            | "AlignPosition"
            | "AlignOrientation"
            | "LinearVelocity"
            | "AngularVelocity"
            | "LineForce"
            | "TorsionSpringConstraint"
    )
}

/// A frame fixed in a body: the body and the frame's pose in it.
pub(crate) type Frame = (RigidBodyHandle, CFrame);

/// Where an aligner brings its frame: a frame fixed in the world, or one
/// fixed in a body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Goal {
    World(CFrame),
    Frame(Frame),
}

/// The most force or torque a mover may use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Limit {
    None,
    Magnitude(f32),
    /// On each axis of the world, or of a frame.
    PerAxis(Vec3, Option<Frame>),
}

/// How an aligner that isn't rigid closes on its goal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Approach {
    pub responsiveness: f32,
    /// The most speed, linear or angular.
    pub max_speed: f32,
    pub limit: Limit,
}

/// Which of its frame's axes an AlignOrientation turns to the goal's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Axes {
    All,
    /// The X axes point the same way; the turn about them is free.
    Parallel,
    /// The X axes are at a right angle.
    Perpendicular,
    /// X points at this place in the world.
    LookAt(Vec3),
}

/// The velocity a LinearVelocity keeps, in its frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Wanted {
    Vector(Vec3),
    Line(Vec3, f32),
    /// Two tangents and the speed along each.
    Plane([Vec3; 2], Vec2),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Mover {
    pub id: InstanceId,
    /// The body pushed, and the mover's frame in it: its part's, or
    /// Attachment0's.
    pub at: Frame,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    /// A force along world axes or `relative` to a frame, at the center of
    /// mass or at `point` in the mover's frame.
    Force {
        force: Vec3,
        relative: Option<Frame>,
        point: Option<Vec3>,
    },
    Torque {
        torque: Vec3,
        relative: Option<Frame>,
    },
    Velocity {
        target: Vec3,
        max_force: Vec3,
    },
    AngularVelocity {
        target: Vec3,
        max_torque: Vec3,
    },
    Position {
        target: Vec3,
        p: f32,
        d: f32,
        max_force: Vec3,
    },
    Gyro {
        target: Mat3,
        p: f32,
        d: f32,
        max_accel: Vec3,
    },
    Rocket {
        target: Vec3,
        max_speed: f32,
        max_thrust: f32,
        radius: f32,
        turn_p: f32,
        turn_d: f32,
        max_accel: Vec3,
        cartoon: f32,
        fixed_step: bool,
    },
    /// Pulls the mover's frame and `other` together along the line between
    /// them.
    Spring {
        other: Frame,
        stiffness: f32,
        damping: f32,
        free_length: f32,
        max_force: f32,
    },
    /// Brings the mover's frame to the goal's place, pulling at the frame
    /// or at the center of mass (AlignPosition). Rigid without an
    /// `approach`.
    AlignPosition {
        goal: Goal,
        at_center: bool,
        reaction: bool,
        approach: Option<Approach>,
    },
    /// Turns the mover's frame as the goal's (AlignOrientation).
    AlignOrientation {
        goal: Goal,
        axes: Axes,
        reaction: bool,
        approach: Option<Approach>,
    },
    /// Keeps the body's velocity, in the world's axes or `relative` to a
    /// frame and its body's motion (LinearVelocity).
    LinearVelocity {
        wanted: Wanted,
        relative: Option<Frame>,
        /// The body `relative` is fixed in is pushed back.
        reaction: bool,
        limit: Limit,
    },
    Spin {
        wanted: Vec3,
        relative: Option<Frame>,
        reaction: bool,
        limit: Limit,
    },
    Line {
        other: Frame,
        magnitude: f32,
        inverse_square: Option<f32>,
        at_center: bool,
        reaction: bool,
    },
    Torsion {
        other: Frame,
        stiffness: f32,
        damping: f32,
        max_torque: f32,
    },
}

/// How BodyPosition's and BodyGyro's D acts. The settled approach speed
/// matches a damper of D up to about 384, then of D²/384 (observed for D
/// from 70 to 5000 with P 1000 and 10000; Approximation of whatever
/// Roblox does).
fn damping(d: f32) -> f32 {
    let d = d.abs();
    d.max(d * d / 384.0)
}

/// RocketPropulsion's target point: the Target part's position plus
/// TargetOffset, or TargetOffset alone without a Target (Inference).
fn rocket_target(dom: &Dom, id: InstanceId) -> Vec3 {
    let offset = dom
        .vector3_property(id, "TargetOffset")
        .unwrap_or(Vec3::ZERO);
    match dom.ref_property(id, "Target") {
        Some(t) => {
            dom.cframe_property(t, "CFrame")
                .unwrap_or(CFrame::IDENTITY)
                .position
                + offset
        }
        None => offset,
    }
}

impl Mover {
    /// Read mover `id`. `frame_of` gives a part's body and its pose in it.
    /// Rockets act only once `fired`.
    pub(crate) fn read(
        dom: &Dom,
        id: InstanceId,
        fired: bool,
        frame_of: impl Fn(InstanceId) -> Option<Frame>,
    ) -> Option<Self> {
        let class = dom.class_name(id);
        let in_frame = |att: InstanceId| {
            let (part, cf) = attachment(dom, att)?;
            let (body, offset) = frame_of(part)?;
            Some((body, offset * cf))
        };
        // Constraints act through Attachment0 (and Attachment1).
        if acts_through_attachments(class) {
            if dom.is_destroyed(id) || !dom.bool_property(id, "Enabled").unwrap_or(true) {
                return None;
            }
            let a0 = dom.ref_property(id, "Attachment0")?;
            let at = in_frame(a0)?;
            let other = || dom.ref_property(id, "Attachment1").and_then(in_frame);
            let flag = |name| dom.bool_property(id, name).unwrap_or(false);
            let number = |name, or| dom.float_property(id, name).unwrap_or(or);
            let vector = |name| dom.vector3_property(id, name).unwrap_or(Vec3::ZERO);
            let frame_named = |name| match dom.enum_item_property(id, name) {
                Some("Attachment0") => Some(Some(at)),
                Some("Attachment1") => other().map(Some),
                _ => Some(None),
            };
            let one = dom.enum_item_property(id, "Mode") == Some("OneAttachment");
            let rigid = flag("RigidityEnabled");
            let relative = || match dom.enum_item_property(id, "RelativeTo") {
                Some("Attachment1") => dom.ref_property(id, "Attachment1").and_then(in_frame),
                Some("World") => None,
                _ => Some(at),
            };
            let kind = match class {
                "VectorForce" => Kind::Force {
                    force: dom.vector3_property(id, "Force").unwrap_or(Vec3::ZERO),
                    relative: relative(),
                    point: (!dom
                        .bool_property(id, "ApplyAtCenterOfMass")
                        .unwrap_or(false))
                    .then_some(Vec3::ZERO),
                },
                "Torque" => Kind::Torque {
                    torque: dom.vector3_property(id, "Torque").unwrap_or(Vec3::ZERO),
                    relative: relative(),
                },
                "AlignPosition" => Kind::AlignPosition {
                    goal: if one {
                        Goal::World(CFrame::from_position(vector("Position")))
                    } else {
                        Goal::Frame(other()?)
                    },
                    at_center: flag("ApplyAtCenterOfMass"),
                    reaction: flag("ReactionForceEnabled"),
                    approach: (!rigid).then_some(()).and_then(|()| {
                        Some(Approach {
                            responsiveness: number("Responsiveness", 10.0),
                            max_speed: number("MaxVelocity", f32::INFINITY),
                            limit: match dom.enum_item_property(id, "ForceLimitMode") {
                                Some("PerAxis") => Limit::PerAxis(
                                    vector("MaxAxesForce"),
                                    frame_named("ForceRelativeTo")?,
                                ),
                                _ => Limit::Magnitude(number("MaxForce", 0.0)),
                            },
                        })
                    }),
                },
                "AlignOrientation" => Kind::AlignOrientation {
                    goal: if one {
                        Goal::World(
                            dom.cframe_property(id, "CFrame")
                                .unwrap_or(CFrame::IDENTITY),
                        )
                    } else {
                        Goal::Frame(other()?)
                    },
                    axes: match dom.enum_item_property(id, "AlignType") {
                        Some("PrimaryAxisParallel") => Axes::Parallel,
                        Some("PrimaryAxisPerpendicular") => Axes::Perpendicular,
                        Some("Perpendicular") if flag("PrimaryAxisOnly") => Axes::Perpendicular,
                        Some("PrimaryAxisLookAt") if one => Axes::LookAt(vector("LookAtPosition")),
                        _ if flag("PrimaryAxisOnly") => Axes::Parallel,
                        _ => Axes::All,
                    },
                    reaction: flag("ReactionTorqueEnabled"),
                    approach: (!rigid).then(|| Approach {
                        responsiveness: number("Responsiveness", 10.0),
                        max_speed: number("MaxAngularVelocity", f32::INFINITY),
                        limit: Limit::Magnitude(number("MaxTorque", 0.0)),
                    }),
                },
                "LinearVelocity" => {
                    let relative = frame_named("RelativeTo")?;
                    let mode = dom.enum_item_property(id, "VelocityConstraintMode");
                    let per_axis = dom.enum_item_property(id, "ForceLimitMode") == Some("PerAxis");
                    let plane = |name| {
                        let v = dom.vector2_property(id, name).map_or(Vec2::ZERO, |v| v.0);
                        Vec3::new(v.x, v.y, 0.0)
                    };
                    let axis = |own: Vec3, in_world| {
                        if relative.is_some() {
                            own
                        } else {
                            vector(in_world).normalize_or_zero()
                        }
                    };
                    Kind::LinearVelocity {
                        wanted: match mode {
                            Some("Line") => Wanted::Line(
                                axis(Vec3::X, "LineDirection"),
                                number("LineVelocity", 0.0),
                            ),
                            Some("Plane") => Wanted::Plane(
                                [
                                    axis(Vec3::X, "PrimaryTangentAxis"),
                                    axis(Vec3::Y, "SecondaryTangentAxis"),
                                ],
                                plane("PlaneVelocity").truncate(),
                            ),
                            _ => Wanted::Vector(vector("VectorVelocity")),
                        },
                        relative,
                        reaction: dom.enum_item_property(id, "RelativeTo") == Some("Attachment1")
                            && dom
                                .bool_property(id, "ReactionForceEnabled")
                                .unwrap_or(true),
                        limit: if !dom.bool_property(id, "ForceLimitsEnabled").unwrap_or(true) {
                            Limit::None
                        } else if per_axis && mode == Some("Plane") {
                            // Read against the two tangents, held as X and Y.
                            Limit::PerAxis(plane("MaxPlanarAxesForce"), relative)
                        } else if per_axis && mode != Some("Line") {
                            Limit::PerAxis(vector("MaxAxesForce"), relative)
                        } else {
                            Limit::Magnitude(number("MaxForce", 0.0))
                        },
                    }
                }
                "AngularVelocity" => Kind::Spin {
                    wanted: vector("AngularVelocity"),
                    relative: frame_named("RelativeTo")?,
                    reaction: flag("ReactionTorqueEnabled")
                        && dom.enum_item_property(id, "RelativeTo") == Some("Attachment1"),
                    limit: Limit::Magnitude(number("MaxTorque", 0.0)),
                },
                "LineForce" => Kind::Line {
                    other: other()?,
                    magnitude: number("Magnitude", 0.0),
                    inverse_square: flag("InverseSquareLaw")
                        .then(|| number("MaxForce", f32::INFINITY).abs()),
                    at_center: flag("ApplyAtCenterOfMass"),
                    reaction: flag("ReactionForceEnabled"),
                },
                "TorsionSpringConstraint" => Kind::Torsion {
                    other: other()?,
                    stiffness: number("Stiffness", 0.0).max(0.0),
                    damping: number("Damping", 0.0).max(0.0),
                    max_torque: number("MaxTorque", 0.0).abs(),
                },
                _ => {
                    let [_, a1] = attachments(dom, id)?;
                    Kind::Spring {
                        other: in_frame(a1)?,
                        stiffness: dom.float_property(id, "Stiffness").unwrap_or(0.0),
                        damping: dom.float_property(id, "Damping").unwrap_or(0.0),
                        free_length: dom.float_property(id, "FreeLength").unwrap_or(0.0),
                        max_force: dom.float_property(id, "MaxForce").unwrap_or(0.0),
                    }
                }
            };
            return Some(Self { id, at, kind });
        }
        let at = frame_of(dom.parent(id)?)?;
        let kind = match class {
            "BodyForce" => Kind::Force {
                force: dom.vector3_property(id, "Force").unwrap_or(Vec3::ZERO),
                relative: None,
                point: None,
            },
            // The force is in the part's frame, at Location in it.
            "BodyThrust" => Kind::Force {
                force: dom.vector3_property(id, "Force").unwrap_or(Vec3::ZERO),
                relative: Some(at),
                point: Some(dom.vector3_property(id, "Location").unwrap_or(Vec3::ZERO)),
            },
            "BodyVelocity" => Kind::Velocity {
                target: dom.vector3_property(id, "Velocity").unwrap_or(Vec3::ZERO),
                max_force: dom.vector3_property(id, "MaxForce").unwrap_or(Vec3::ZERO),
            },
            "BodyAngularVelocity" => Kind::AngularVelocity {
                target: dom
                    .vector3_property(id, "AngularVelocity")
                    .unwrap_or(Vec3::ZERO),
                max_torque: dom.vector3_property(id, "MaxTorque").unwrap_or(Vec3::ZERO),
            },
            "BodyPosition" => Kind::Position {
                target: dom.vector3_property(id, "Position").unwrap_or(Vec3::ZERO),
                p: dom.float_property(id, "P").unwrap_or(0.0),
                d: damping(dom.float_property(id, "D").unwrap_or(0.0)),
                max_force: dom.vector3_property(id, "MaxForce").unwrap_or(Vec3::ZERO),
            },
            "BodyGyro" => Kind::Gyro {
                target: dom
                    .cframe_property(id, "CFrame")
                    .unwrap_or(CFrame::IDENTITY)
                    .rotation,
                p: dom.float_property(id, "P").unwrap_or(0.0),
                d: damping(dom.float_property(id, "D").unwrap_or(0.0)),
                max_accel: dom.vector3_property(id, "MaxTorque").unwrap_or(Vec3::ZERO),
            },
            "RocketPropulsion" if fired => Kind::Rocket {
                target: rocket_target(dom, id),
                max_speed: dom.float_property(id, "MaxSpeed").unwrap_or(0.0),
                max_thrust: dom.float_property(id, "MaxThrust").unwrap_or(0.0),
                radius: dom.float_property(id, "TargetRadius").unwrap_or(0.0),
                turn_p: dom.float_property(id, "TurnP").unwrap_or(0.0),
                turn_d: dom.float_property(id, "TurnD").unwrap_or(0.0).abs(),
                max_accel: dom.vector3_property(id, "MaxTorque").unwrap_or(Vec3::ZERO),
                cartoon: dom
                    .float_property(id, "CartoonFactor")
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0),
                fixed_step: dom
                    .find_service("Workspace")
                    .and_then(|ws| dom.enum_property(ws, "PhysicsSteppingMethod"))
                    == Some(FIXED_STEPPING),
            },
            _ => return None,
        };
        Some(Self { id, at, kind })
    }
}

pub(crate) struct State {
    pub(crate) pose: CFrame,
    pub(crate) com: Vec3,
    pub(crate) v: Vec3,
    pub(crate) w: Vec3,
    pub(crate) mass: f32,
    inertia: AngularInertia,
    inv_inertia: AngularInertia,
    pub(crate) dynamic: bool,
    extents: Vec3,
    /// Awake and moving fast enough to wake what a mover joins it to.
    wakes: bool,
}

/// How fast an awake assembly moves, and how fast the farthest point of
/// its bounding sphere turns, before it wakes a resting one joined to it
/// (creator-docs physics/sleep-system.md: Neighbor Linear Velocity 0.48
/// studs/s, Neighbor Rotational Velocity 0.59). An awake neighbor slower
/// than both leaves it asleep: two assemblies a spring joins would
/// otherwise keep each other up for good.
const NEIGHBOR_SPEED: f32 = 0.48;
const NEIGHBOR_TURN_SPEED: f32 = 0.59;

/// How far from its goal, in studs or radians, an aligner still wakes its
/// body: closer, it holds still and the body may sleep (Approximation).
const ALIGNED: f32 = 0.01;

impl State {
    pub(crate) fn of(rb: &RigidBody) -> Self {
        Self {
            pose: cframe_of(rb.position()),
            com: rb.center_of_mass(),
            v: rb.linvel(),
            w: rb.angvel(),
            mass: rb.mass(),
            inertia: rb.mass_properties().effective_angular_inertia(),
            inv_inertia: rb.mass_properties().effective_world_inv_inertia,
            dynamic: rb.is_dynamic(),
            extents: Vec3::ZERO,
            wakes: rb.is_dynamic()
                && !rb.is_sleeping()
                && (rb.linvel().length() > NEIGHBOR_SPEED
                    || rb.angvel().length() * rb.mass_properties().max_extent()
                        > NEIGHBOR_TURN_SPEED),
        }
    }

    fn velocity_at(&self, p: Vec3) -> Vec3 {
        self.v + self.w.cross(p - self.com)
    }

    /// The torque that gives angular acceleration `alpha`.
    pub(crate) fn torque_for(&self, alpha: Vec3) -> Vec3 {
        self.inertia * alpha
    }

    pub(crate) fn turned_by(&self, torque: Vec3) -> Vec3 {
        self.inv_inertia * torque
    }

    /// The acceleration each unit of force gives the point the force is
    /// applied at: `p`, or the center of mass. Nothing for a body that
    /// forces don't move.
    pub(crate) fn give(&self, p: Option<Vec3>) -> Mat3 {
        if !self.dynamic {
            return Mat3::ZERO;
        }
        let straight = Mat3::from_diagonal(Vec3::splat(1.0 / self.mass));
        let Some(r) = p.map(|p| p - self.com) else {
            return straight;
        };
        let turned = |axis: Vec3| (self.inv_inertia * r.cross(axis)).cross(r);
        straight + Mat3::from_cols(turned(Vec3::X), turned(Vec3::Y), turned(Vec3::Z))
    }

    /// The angular acceleration each unit of torque gives.
    fn give_turn(&self) -> Mat3 {
        if !self.dynamic {
            return Mat3::ZERO;
        }
        let inv = self.inv_inertia;
        Mat3::from_cols(inv * Vec3::X, inv * Vec3::Y, inv * Vec3::Z)
    }
}

impl Approach {
    fn velocity(&self, err: Vec3, now: Vec3, h: f32) -> Vec3 {
        let rate = self.responsiveness.max(0.0) * 0.5;
        ((now * (1.0 - rate * h) + err * (rate * rate * h)) * (-rate * h).exp())
            .clamp_length_max(self.max_speed.abs())
    }
}

pub(crate) fn inertia_of_free_axes(give: Mat3) -> Mat3 {
    let turns = Vec3::new(give.x_axis.x, give.y_axis.y, give.z_axis.z);
    let most = turns.max_element();
    if most <= 0.0 {
        return Mat3::ZERO;
    }
    let free = Mat3::from_diagonal(Vec3::select(turns.cmpgt(Vec3::ZERO), Vec3::ONE, Vec3::ZERO));
    let locked = Mat3::IDENTITY - free;
    free * (give / most + locked).inverse() * free / most
}

pub(crate) fn stoppable(slowing: f32, gap: f32, h: f32) -> f32 {
    if slowing > 0.0 && slowing.is_finite() {
        slowing * ((h * h + 2.0 * gap / slowing).sqrt() - h)
    } else {
        f32::INFINITY
    }
}

/// The velocity an aligner asks to close `err`: all of it within the step
/// when rigid.
fn closing(
    approach: &Option<Approach>,
    err: Vec3,
    now: Vec3,
    h: f32,
    mass: Mat3,
    held: Vec3,
    rotation_of: impl Fn(Option<Frame>) -> Option<Mat3>,
) -> Vec3 {
    let Some(a) = approach else {
        return err / h;
    };
    let v = a.velocity(err, now, h);
    match a.limit {
        Limit::None => v,
        Limit::Magnitude(max) => {
            let Some(n) = v.try_normalize() else {
                return v;
            };
            v.clamp_length_max(stoppable(
                slowing(mass * n, mass * held, max),
                err.dot(n),
                h,
            ))
        }
        Limit::PerAxis(max, frame) => {
            let Some(r) = rotation_of(frame) else {
                return v;
            };
            let [along, gap, weight] = [v, err, mass * held].map(|x| r.transpose() * x);
            let mut most = Vec3::INFINITY;
            for i in 0..3 {
                let give = r.col(i).dot(mass * r.col(i));
                let slows = (max[i].abs() + weight[i] * along[i].signum()) / give;
                most[i] = stoppable(slows, gap[i].abs(), h);
            }
            if along.abs().cmple(most).all() {
                v
            } else {
                r * along.clamp(-most, most)
            }
        }
    }
}

fn slowing(push: Vec3, weight: Vec3, max: f32) -> f32 {
    let along = push.dot(weight);
    let spare = max * max - weight.length_squared();
    if spare <= 0.0 {
        return 0.0;
    }
    let size = push.length_squared();
    (along + (along * along + size * spare).sqrt()) / size
}

impl Limit {
    /// `f` held to the limit; `rotation_of` gives a frame's axes in the
    /// world.
    fn hold(&self, f: Vec3, rotation_of: impl Fn(Option<Frame>) -> Option<Mat3>) -> Vec3 {
        match *self {
            Self::None => f,
            Self::Magnitude(max) => f.clamp_length_max(max.abs()),
            Self::PerAxis(max, frame) => match rotation_of(frame) {
                Some(r) => r * clamp_axes(r.transpose() * f, max),
                None => Vec3::ZERO,
            },
        }
    }
}

/// The turn from rotation `from` to `to`, as its axis times its angle.
pub(crate) fn turn(from: Mat3, to: Mat3) -> Vec3 {
    let q = Quat::from_mat3(&(to * from.transpose())).normalize();
    let (axis, angle) = if q.w < 0.0 { -q } else { q }.to_axis_angle();
    axis * angle
}

/// The turn that brings direction `x` to `angle` from direction `to`.
/// Nothing when the two are in line, where no one turn is the shortest.
pub(crate) fn swing(x: Vec3, to: Vec3, angle: f32) -> Vec3 {
    let across = x.cross(to);
    match across.try_normalize() {
        Some(axis) => axis * (across.length().atan2(x.dot(to)) - angle),
        None => Vec3::ZERO,
    }
}

fn clamp_axes(v: Vec3, max: Vec3) -> Vec3 {
    let max = max.abs();
    v.clamp(-max, max)
}

/// One implicit step of a spring-damper's acceleration (stable for any
/// gains, which Roblox's defaults need at 240 Hz). `external` is the
/// acceleration acting besides (gravity), solved with it so the spring
/// rests where `p · err` balances it, as in Roblox.
fn spring_accel(err: Vec3, v: Vec3, p: f32, d: f32, h: f32, external: Vec3) -> Vec3 {
    let next = (v + h * (p * err + external)) / (1.0 + h * d + h * h * p);
    (next - v) / h - external
}

/// The axis-times-sine rotation from `r` to `target`.
fn rotation_error(r: Mat3, target: Mat3) -> Vec3 {
    0.5 * (r.x_axis.cross(target.x_axis)
        + r.y_axis.cross(target.y_axis)
        + r.z_axis.cross(target.z_axis))
}

/// A BodyGyro-style turn toward an error, as an angular acceleration.
fn gyro_accel(err: Vec3, w: Vec3, p: f32, d: f32, h: f32) -> Vec3 {
    spring_accel(err, w, p / 4.0, d / 4.0, h, Vec3::ZERO)
}

const RIGID_SPEED: f32 = 400.0;

const FLIPPING_HZ: f32 = 120.0;
const PINNED_HZ: f32 = 240.0;

pub(crate) fn steps_per_step(speed: f32, extent: f32) -> u32 {
    if speed > 87.0 * extent + 56.0 {
        1
    } else if speed > 29.0 * extent + 14.0 {
        2
    } else {
        4
    }
}

pub(crate) const FIXED_STEPPING: u32 = 1;

const FIXED_ROCKET_TURN: f32 = 0.8425;
const MEASURED_TURN_P: f32 = 12000.0;
const MEASURED_TURN_D: f32 = 2000.0;

#[derive(Default)]
pub(crate) struct Held {
    flips: FxHashMap<InstanceId, Option<Vec3>>,
    waits: FxHashMap<InstanceId, u32>,
}

impl Held {
    pub(crate) fn remove(&mut self, id: &InstanceId) {
        self.flips.remove(id);
        self.waits.remove(id);
    }
}

/// What a mover adds to a body this step.
#[derive(Default)]
struct Push {
    force: Vec3,
    torque: Vec3,
    /// Forces at points (force, world point).
    at: Vec<(Vec3, Vec3)>,
    /// What a rigid aligner gives at once, before the step: an impulse at
    /// the center and a turning one. A force is
    /// spread over the step by the solver, which moves the body with
    /// less than the velocity asked.
    sudden: Vec3,
    sudden_turn: Vec3,
    kick: Vec3,
    /// Whether the push wakes the body: holding still doesn't.
    wake: bool,
}

impl Mover {
    pub(crate) fn bodies(&self) -> impl Iterator<Item = RigidBodyHandle> {
        let other = match &self.kind {
            Kind::Force { relative, .. } | Kind::Torque { relative, .. } => relative.map(|f| f.0),
            Kind::Spring { other, .. } | Kind::Line { other, .. } | Kind::Torsion { other, .. } => {
                Some(other.0)
            }
            Kind::AlignPosition { goal, .. } | Kind::AlignOrientation { goal, .. } => match goal {
                Goal::Frame(f) => Some(f.0),
                Goal::World(_) => None,
            },
            Kind::LinearVelocity { relative, .. } | Kind::Spin { relative, .. } => {
                relative.map(|f| f.0)
            }
            _ => None,
        };
        std::iter::once(self.at.0).chain(other)
    }

    pub(crate) fn turns_about_vertical(&self, body: RigidBodyHandle) -> bool {
        if self.at.0 != body {
            return false;
        }
        match &self.kind {
            Kind::AngularVelocity { max_torque, .. } => max_torque.y != 0.0,
            Kind::Gyro { max_accel, .. } => max_accel.y != 0.0,
            Kind::Spin { limit, .. } => *limit != Limit::Magnitude(0.0),
            Kind::AlignOrientation { approach, .. } => {
                approach.is_none_or(|a| a.limit != Limit::Magnitude(0.0))
            }
            _ => false,
        }
    }

    /// Whether the mover moves its body `s` on its own, rather than
    /// holding it where it is.
    fn asks_motion(&self, s: &State) -> bool {
        match &self.kind {
            Kind::Velocity { target, .. } | Kind::AngularVelocity { target, .. } => {
                *target != Vec3::ZERO
            }
            Kind::LinearVelocity { wanted, .. } => match wanted {
                Wanted::Vector(v) => *v != Vec3::ZERO,
                Wanted::Line(_, speed) => *speed != 0.0,
                Wanted::Plane(_, v) => *v != Vec2::ZERO,
            },
            Kind::Spin { wanted, .. } => *wanted != Vec3::ZERO,
            Kind::Rocket { target, radius, .. } => {
                (s.pose * self.at.1).position.distance(*target) > *radius
            }
            _ => false,
        }
    }

    fn pushes_the_other(&self) -> bool {
        match self.kind {
            Kind::Spring { .. } | Kind::Torsion { .. } => true,
            Kind::Line { reaction, .. } | Kind::Spin { reaction, .. } => reaction,
            _ => false,
        }
    }
}

/// Apply every mover's forces for one step of `h` seconds, replacing last
/// step's. `forced` holds the bodies pushed last step.
pub(crate) fn apply<'a>(
    world: &mut PhysicsWorld,
    movers: impl Iterator<Item = &'a Mover> + Clone,
    h: f32,
    forced: &mut Vec<RigidBodyHandle>,
    held: &mut Held,
) {
    profiling::scope!("movers::apply");
    for b in forced.drain(..) {
        if let Some(rb) = world.bodies.get_mut(b) {
            rb.reset_forces(false);
            rb.reset_torques(false);
        }
    }
    let gravity = world.gravity;
    let mut states: FxHashMap<RigidBodyHandle, State> = FxHashMap::default();
    for b in movers.clone().flat_map(Mover::bodies) {
        if !states.contains_key(&b)
            && let Some(rb) = world.bodies.get(b)
        {
            states.insert(b, State::of(rb));
        }
    }
    for m in movers.clone() {
        if matches!(m.kind, Kind::Rocket { .. })
            && let Some(rb) = world.bodies.get(m.at.0)
            && let Some(s) = states.get_mut(&m.at.0)
        {
            s.extents = extents(rb, &world.colliders);
        }
    }
    let pushes = pushes(movers, &states, h, gravity, held);
    for (b, push) in pushes {
        if !states.get(&b).is_some_and(|s| s.dynamic) {
            continue;
        }
        let Some(rb) = world.bodies.get_mut(b) else {
            continue;
        };
        let wake = push.wake;
        rb.add_force(push.force, wake);
        rb.add_torque(push.torque, wake);
        for (f, p) in push.at {
            rb.add_force_at_point(f, p, wake);
        }
        // A sleeping body left asleep isn't stepped, and would keep the
        // velocity given.
        if wake || !rb.is_sleeping() {
            let fastest = rb.linvel().length().max(RIGID_SPEED);
            let rigid = push.sudden != Vec3::ZERO;
            rb.apply_impulse(push.sudden, wake);
            rb.apply_torque_impulse(push.sudden_turn, wake);
            if rigid && rb.linvel().length() > fastest {
                rb.set_linvel(rb.linvel().normalize() * fastest, false);
            }
            rb.apply_impulse(push.kick, wake);
        }
        forced.push(b);
    }
}

pub(crate) fn extents(rb: &RigidBody, colliders: &ColliderSet) -> Vec3 {
    rb.colliders()
        .iter()
        .filter_map(|&c| colliders.get(c))
        .map(|co| {
            co.shape()
                .compute_aabb(&co.position_wrt_parent().copied().unwrap_or_default())
        })
        .reduce(|mut all, one| {
            all.merge(&one);
            all
        })
        .map_or(Vec3::ZERO, |b| b.maxs - b.mins)
}

/// What every mover asks of its bodies this step, from the bodies' state
/// before it.
fn pushes<'a>(
    movers: impl Iterator<Item = &'a Mover> + Clone,
    states: &FxHashMap<RigidBodyHandle, State>,
    h: f32,
    gravity: Vec3,
    held: &mut Held,
) -> FxHashMap<RigidBodyHandle, Push> {
    let mut pushes: FxHashMap<RigidBodyHandle, Push> = FxHashMap::default();
    let rotation_of = |rel: Option<Frame>| match rel {
        Some((b, f)) => states.get(&b).map(|s| (s.pose * f).rotation),
        None => Some(Mat3::IDENTITY),
    };
    let mut carried: FxHashMap<RigidBodyHandle, Vec3> = FxHashMap::default();
    for m in movers.clone() {
        if let Kind::Force {
            force, relative, ..
        } = &m.kind
            && let Some(r) = rotation_of(*relative)
        {
            *carried.entry(m.at.0).or_default() += r * *force;
        }
    }
    for m in movers {
        let (body, frame) = m.at;
        let Some(s) = states.get(&body) else {
            continue;
        };
        // A spring between an anchored part and a free one still pulls
        // the free one.
        if !s.dynamic && !m.pushes_the_other() {
            continue;
        }
        let world_frame = s.pose * frame;
        // A mover wakes its body when it asks for motion, or when a body
        // it reads moves.
        let moved = |b: RigidBodyHandle| states.get(&b).is_some_and(|o| o.wakes);
        pushes.entry(body).or_default().wake |=
            m.asks_motion(s) || m.bodies().any(|b| b != body && moved(b));
        match &m.kind {
            Kind::Force {
                force,
                relative,
                point,
            } => {
                let Some(r) = rotation_of(*relative) else {
                    continue;
                };
                let f = r * *force;
                match point {
                    Some(p) => pushes
                        .entry(body)
                        .or_default()
                        .at
                        .push((f, world_frame.position + world_frame.rotation * *p)),
                    None => pushes.entry(body).or_default().force += f,
                }
            }
            Kind::Torque { torque, relative } => {
                if let Some(r) = rotation_of(*relative) {
                    pushes.entry(body).or_default().torque += r * *torque;
                }
            }
            Kind::Velocity { target, max_force } => {
                let a = (*target - s.v) / h - gravity;
                pushes.entry(body).or_default().force += clamp_axes(s.mass * a, *max_force);
            }
            Kind::AngularVelocity { target, max_torque } => {
                let alpha = (*target - s.w) / h;
                pushes.entry(body).or_default().torque +=
                    clamp_axes(s.torque_for(alpha), *max_torque);
            }
            Kind::Position {
                target,
                p,
                d,
                max_force,
            } => {
                let err = *target - world_frame.position;
                let a = spring_accel(err, s.v, *p, *d, h, Vec3::ZERO) - gravity;
                pushes.entry(body).or_default().force += clamp_axes(s.mass * a, *max_force);
            }
            Kind::Gyro {
                target,
                p,
                d,
                max_accel,
            } => {
                let err = rotation_error(world_frame.rotation, *target);
                let alpha = clamp_axes(gyro_accel(err, s.w, *p, *d, h), *max_accel);
                pushes.entry(body).or_default().torque += s.torque_for(alpha);
            }
            Kind::Rocket {
                target,
                max_speed,
                max_thrust,
                radius,
                turn_p,
                turn_d,
                max_accel,
                cartoon,
                fixed_step,
            } => {
                let r = world_frame.rotation;
                let look = -r.z_axis;
                let to = *target - world_frame.position;
                let dist = to.length();
                let dir = if dist > 1e-6 { to / dist } else { look };
                let flips =
                    dist > *radius && max_thrust.abs() / s.mass / FLIPPING_HZ > max_speed.max(1e-3);
                let pinned = flips && max_thrust.abs() / s.mass / PINNED_HZ > max_speed.max(1e-3);
                let steps = if *fixed_step {
                    1
                } else if flips {
                    2
                } else {
                    let along = world_frame.rotation.transpose() * s.v.normalize_or_zero();
                    steps_per_step(s.v.length(), along.abs().dot(s.extents))
                };
                let waits = held.waits.entry(m.id).or_default();
                let acts = *waits == 0;
                *waits = if acts { steps - 1 } else { *waits - 1 };
                let span = steps as f32 * h;
                let weight = s.mass * -gravity;
                let fly = || rocket_thrust(s, dir, *max_speed, max_thrust.abs(), gravity);
                let still = |over: f32| {
                    (s.mass * (-s.v / over - gravity)).clamp_length_max(max_thrust.abs())
                };
                let thrust = if pinned {
                    hold_for_two_steps(&mut held.flips, m.id, fly)
                } else if dist > *radius {
                    fly()
                } else {
                    still(span)
                };
                let push = pushes.entry(body).or_default();
                if pinned || steps == 1 {
                    push.force += thrust;
                } else {
                    push.force += weight;
                    if acts {
                        push.kick += (thrust - weight) * span;
                    }
                }
                if !acts {
                    continue;
                }
                let toward = |thrust: Vec3| {
                    (*cartoon * dir + (1.0 - *cartoon) * thrust.normalize_or(dir)).normalize_or(dir)
                };
                let aim = match rocket_drive(weight, dir, max_thrust.abs()) {
                    Some(drive) if pinned => {
                        let back = 2.0 * weight - drive;
                        (toward(drive) + toward(back)).normalize_or(dir)
                    }
                    _ => toward(thrust),
                };
                // Inference: MaxTorque's default (no Z) leaves the rocket's
                // roll free, so it limits the rocket's own axes.
                let err = look.cross(aim);
                let measured = turn_p.abs() <= MEASURED_TURN_P && *turn_d <= MEASURED_TURN_D;
                let alpha = if measured {
                    fixed_rocket_turn(err, s.w, *turn_p, *turn_d)
                } else {
                    gyro_accel(err, s.w, *turn_p / 4.0, *turn_d / 4.0, span)
                };
                let local = clamp_axes(r.transpose() * alpha, *max_accel);
                let torque = s.torque_for(r * local);
                if steps == 1 {
                    push.torque += torque;
                } else {
                    push.sudden_turn += torque * span;
                }
            }
            Kind::AlignPosition {
                goal,
                at_center,
                reaction,
                approach,
            } => {
                let p0 = world_frame.position;
                // The goal's place, how fast it moves, and its body when
                // that one is pushed back.
                let (p1, v1, back) = match goal {
                    Goal::World(cf) => (cf.position, (Vec3::ZERO, Vec3::ZERO), None),
                    Goal::Frame((b, f)) => {
                        let Some(o) = states.get(b) else {
                            continue;
                        };
                        let p1 = (o.pose * *f).position;
                        let falls = if o.dynamic {
                            gravity + carried.get(b).map_or(Vec3::ZERO, |f| *f / o.mass)
                        } else {
                            Vec3::ZERO
                        };
                        let back = (*reaction && o.dynamic).then_some((*b, o));
                        (p1, (o.velocity_at(p1), falls), back)
                    }
                };
                let err = p1 - p0;
                // The pull gives its point the closing velocity on top of
                // the goal's, and all through the step holds it against
                // gravity as the goal falls.
                let (v1, falls) = v1;
                let pushed = carried.get(&body).map_or(Vec3::ZERO, |f| *f / s.mass);
                let held = falls - gravity - pushed;
                let under_way = approach.is_none() && err.length() > RIGID_SPEED * h;
                let (r0, r1) = if *at_center || under_way {
                    (None, None)
                } else {
                    (Some(p0), Some(p1))
                };
                let mass = (s.give(r0) + back.map_or(Mat3::ZERO, |(_, o)| o.give(r1))).inverse();
                let now = s.velocity_at(p0) - v1;
                let asked = closing(approach, err, now, h, mass, held, rotation_of);
                let dv = asked + v1 - s.velocity_at(p0);
                // A rigid one gives the velocity at once, the others as
                // much of it as their force can in the step.
                let (f, sudden) = match approach {
                    Some(a) => (
                        a.limit.hold(mass * (dv / h + held), rotation_of),
                        Vec3::ZERO,
                    ),
                    None => {
                        let whole = s.give(None) + back.map_or(Mat3::ZERO, |(_, o)| o.give(None));
                        (mass * held, whole.inverse() * dv)
                    }
                };
                let wake = err.length() > ALIGNED;
                let mut pull = |b: RigidBodyHandle, at: Option<Vec3>, sign: f32| {
                    let push = pushes.entry(b).or_default();
                    push.wake |= wake;
                    match at {
                        Some(p) => {
                            push.at.push((sign * f, p));
                            push.sudden += sign * sudden;
                        }
                        None => {
                            push.force += sign * f;
                            push.sudden += sign * sudden;
                        }
                    }
                };
                pull(body, r0, 1.0);
                if let Some((b, _)) = back {
                    pull(b, r1, -1.0);
                }
            }
            Kind::AlignOrientation {
                goal,
                axes,
                reaction,
                approach,
            } => {
                if let Goal::World(cf) = goal
                    && !cf.rotation.is_finite()
                {
                    let push = pushes.entry(body).or_default();
                    push.wake = true;
                    push.sudden_turn = Vec3::NAN;
                    continue;
                }
                let r0 = world_frame.rotation;
                let (r1, w1, back) = match goal {
                    Goal::World(cf) => (cf.rotation, Vec3::ZERO, None),
                    Goal::Frame((b, f)) => {
                        let Some(o) = states.get(b) else {
                            continue;
                        };
                        let back = (*reaction && o.dynamic).then_some((*b, o));
                        ((o.pose * *f).rotation, o.w, back)
                    }
                };
                let err = match axes {
                    Axes::All => turn(r0, r1),
                    Axes::Parallel => swing(r0.x_axis, r1.x_axis, 0.0),
                    Axes::Perpendicular => swing(r0.x_axis, r1.x_axis, std::f32::consts::FRAC_PI_2),
                    Axes::LookAt(p) => match (*p - world_frame.position).try_normalize() {
                        Some(to) => swing(r0.x_axis, to, 0.0),
                        None => Vec3::ZERO,
                    },
                };
                let give = s.give_turn() + back.map_or(Mat3::ZERO, |(_, o)| o.give_turn());
                let inertia = inertia_of_free_axes(give);
                let now = s.w - w1;
                let asked = closing(approach, err, now, h, inertia, Vec3::ZERO, rotation_of);
                let mut dw = asked + w1 - s.w;
                // The turn about the one axis aligned is left alone.
                if *axes != Axes::All {
                    dw -= r0.x_axis * dw.dot(r0.x_axis);
                }
                let turn = inertia * dw;
                // At once when rigid, as with AlignPosition.
                let (torque, sudden) = match approach {
                    Some(a) => (a.limit.hold(turn / h, rotation_of), Vec3::ZERO),
                    None => (Vec3::ZERO, turn),
                };
                for (b, sign) in [(Some(body), 1.0), (back.map(|(b, _)| b), -1.0)] {
                    let Some(b) = b else {
                        continue;
                    };
                    let push = pushes.entry(b).or_default();
                    push.wake |= err.length() > ALIGNED;
                    push.torque += sign * torque;
                    push.sudden_turn += sign * sudden;
                }
            }
            Kind::LinearVelocity {
                wanted,
                relative,
                reaction,
                limit,
            } => {
                let Some(r) = rotation_of(*relative) else {
                    continue;
                };
                // Against the body the frame is fixed in, when it's another.
                let base = relative
                    .filter(|f| f.0 != body)
                    .and_then(|f| states.get(&f.0).map(|o| (f.0, o)));
                let back = base.filter(|(_, o)| *reaction && o.dynamic);
                let falls = |o: &State| if o.dynamic { gravity } else { Vec3::ZERO };
                let rest = base.map_or(Vec3::ZERO, |(_, o)| o.v + falls(o) * h);
                let besides = gravity + carried.get(&body).map_or(Vec3::ZERO, |f| *f / s.mass);
                let dv = rest - s.v - besides * h;
                // The change of velocity asked, on the axes the mode holds.
                let dv = match wanted {
                    Wanted::Vector(v) => r * *v + dv,
                    Wanted::Line(dir, speed) => {
                        let dir = r * *dir;
                        dir * (*speed + dv.dot(dir))
                    }
                    Wanted::Plane(tangents, v) => {
                        let [t0, t1] = tangents.map(|t| r * t);
                        t0 * (v.x + dv.dot(t0)) + t1 * (v.y + dv.dot(t1))
                    }
                };
                let give = 1.0 / s.mass + back.map_or(0.0, |(_, o)| 1.0 / o.mass);
                let f = dv / (h * give);
                let f = match (wanted, limit) {
                    // A plane's two limits are along its tangents.
                    (Wanted::Plane(tangents, _), Limit::PerAxis(max, _)) => {
                        let [t0, t1] = tangents.map(|t| r * t);
                        t0 * f.dot(t0).clamp(-max.x.abs(), max.x.abs())
                            + t1 * f.dot(t1).clamp(-max.y.abs(), max.y.abs())
                    }
                    _ => limit.hold(f, rotation_of),
                };
                pushes.entry(body).or_default().force += f;
                if let Some((b, _)) = back {
                    pushes.entry(b).or_default().force -= f;
                }
            }
            Kind::Spin {
                wanted,
                relative,
                reaction,
                limit,
            } => {
                let Some(r) = rotation_of(*relative) else {
                    continue;
                };
                let base = relative
                    .filter(|f| f.0 != body)
                    .and_then(|f| states.get(&f.0).map(|o| (f.0, o)));
                let back = base.filter(|(_, o)| *reaction && o.dynamic);
                let give = s.give_turn() + back.map_or(Mat3::ZERO, |(_, o)| o.give_turn());
                if give == Mat3::ZERO {
                    continue;
                }
                let dw = r * *wanted + base.map_or(Vec3::ZERO, |(_, o)| o.w) - s.w;
                let torque = limit.hold(inertia_of_free_axes(give) * dw / h, rotation_of);
                pushes.entry(body).or_default().torque += torque;
                if let Some((b, _)) = back {
                    let push = pushes.entry(b).or_default();
                    push.torque -= torque;
                    push.wake |= *wanted != Vec3::ZERO;
                }
            }
            Kind::Line {
                other,
                magnitude,
                inverse_square,
                at_center,
                reaction,
            } => {
                let Some(o) = states.get(&other.0) else {
                    continue;
                };
                let p0 = if *at_center {
                    s.com
                } else {
                    world_frame.position
                };
                let p1 = (o.pose * other.1).position;
                let Some(n) = (p1 - p0).try_normalize() else {
                    continue;
                };
                let f = match inverse_square {
                    Some(max) => (magnitude / p0.distance_squared(p1)).clamp(-max, *max),
                    None => *magnitude,
                };
                pushes.entry(body).or_default().at.push((f * n, p0));
                if *reaction {
                    let o = pushes.entry(other.0).or_default();
                    o.at.push((-f * n, p1));
                    o.wake |= s.wakes;
                }
            }
            Kind::Torsion {
                other,
                stiffness,
                damping,
                max_torque,
            } => {
                let Some(o) = states.get(&other.0) else {
                    continue;
                };
                let y0 = world_frame.rotation.y_axis;
                let y1 = (o.pose * other.1).rotation.y_axis;
                let axis = (y0 + y1).normalize_or(y0);
                let along = Mat3::from_cols(axis * axis.x, axis * axis.y, axis * axis.z);
                let tilting = Mat3::IDENTITY - along;
                let gain = stiffness * h + damping;
                let ahead = tilting * (o.w - s.w);
                let asked = swing(y0, y1, 0.0) * *stiffness + ahead * gain;
                let give = tilting * (s.give_turn() + o.give_turn()) * (h * gain);
                let torque =
                    ((Mat3::IDENTITY + give).inverse() * asked).clamp_length_max(*max_torque);
                pushes.entry(body).or_default().torque += torque;
                let o = pushes.entry(other.0).or_default();
                o.torque -= torque;
                o.wake |= s.wakes;
            }
            Kind::Spring {
                other,
                stiffness,
                damping,
                free_length,
                max_force,
            } => {
                let Some(o) = states.get(&other.0) else {
                    continue;
                };
                let p0 = world_frame.position;
                let p1 = (o.pose * other.1).position;
                let d = p1 - p0;
                let len = d.length();
                if len < 1e-6 {
                    continue;
                }
                let n = d / len;
                let along = (o.velocity_at(p1) - s.velocity_at(p0)).dot(n);
                let f = (stiffness * (len - free_length) + damping * along)
                    .clamp(-max_force.abs(), max_force.abs());
                pushes.entry(body).or_default().at.push((f * n, p0));
                let o = pushes.entry(other.0).or_default();
                o.at.push((-f * n, p1));
                o.wake |= s.wakes;
            }
        }
    }
    pushes
}

fn fixed_rocket_turn(err: Vec3, w: Vec3, p: f32, d: f32) -> Vec3 {
    let gain = FIXED_ROCKET_TURN / 16.0;
    err * (p * gain) - w * (d * gain)
}

fn rocket_drive(weight: Vec3, dir: Vec3, max_thrust: f32) -> Option<Vec3> {
    let along = weight.dot(dir);
    let reach = along * along - weight.length_squared() + max_thrust * max_thrust;
    (reach >= 0.0).then(|| weight + dir * (reach.sqrt() - along))
}

fn hold_for_two_steps(
    held: &mut FxHashMap<InstanceId, Option<Vec3>>,
    id: InstanceId,
    thrust: impl FnOnce() -> Vec3,
) -> Vec3 {
    match held.get_mut(&id) {
        Some(kept) => kept.take().unwrap_or_else(|| *kept.insert(thrust())),
        None => {
            held.insert(id, None);
            thrust()
        }
    }
}

fn rocket_thrust(s: &State, dir: Vec3, max_speed: f32, max_thrust: f32, gravity: Vec3) -> Vec3 {
    let weight = -gravity * s.mass;
    let drive = rocket_drive(weight, dir, max_thrust)
        .unwrap_or_else(|| weight.normalize_or(dir) * max_thrust);
    let top = max_speed.max(1e-3);
    let drag = s.v.normalize_or_zero() * max_thrust * (s.v.length() / top).powi(2);
    let limit = Vec3::splat(max_thrust);
    (drive - drag).clamp(-limit, limit)
}

/// Where a rocket's part is relative to its target's radius, to fire
/// ReachedTarget as it arrives.
pub(crate) fn rocket_arrived(world: &PhysicsWorld, m: &Mover) -> Option<bool> {
    let Kind::Rocket { target, radius, .. } = &m.kind else {
        return None;
    };
    let rb = world.bodies.get(m.at.0)?;
    let p = (cframe_of(rb.position()) * m.at.1).position;
    Some(p.distance(*target) <= *radius)
}
