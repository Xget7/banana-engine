use glam::{Mat3, Vec3};
use rapier3d::parry::shape::TypedShape;
use rapier3d::prelude::*;

use crate::Physics;

mod solid;
mod water;

pub(crate) use water::Wet;

const WATER_DENSITY: f32 = 1.0;
const WATER_DRAG: f32 = 11.7;
const ROUND_SHARE: f32 = std::f32::consts::FRAC_PI_4;

struct Wetted {
    body: RigidBodyHandle,
    lift: Vec3,
    lift_at: Vec3,
    drag: Mat3,
    drag_at: Vec3,
}

fn leaves<'a>(shape: &'a dyn Shape, pose: Pose, out: &mut Vec<(&'a dyn Shape, Pose)>) {
    match shape.as_typed_shape() {
        TypedShape::Compound(compound) => {
            for (local, child) in compound.shapes() {
                leaves(&**child, pose * *local, out);
            }
        }
        _ => out.push((shape, pose)),
    }
}

impl Physics {
    pub(crate) fn float_bodies(&mut self, h: f32) {
        if self.terrain.instance.is_none() || self.terrain.grid().chunks().next().is_none() {
            return;
        }
        profiling::scope!("Physics::float_bodies");
        let mut wetted = Vec::new();
        let mut levels = Vec::new();
        let gravity = self.world.gravity;
        let mut awake: Vec<_> = self.world.islands.active_bodies().collect();
        if !self.stale.is_empty() {
            awake.extend(self.stale.iter().copied());
            awake.sort_unstable_by_key(|h| h.into_raw_parts());
            awake.dedup();
        }
        let whole_rigs = self.swimming_r6();
        for handle in awake {
            let Some(rb) = self.world.bodies.get(handle) else {
                continue;
            };
            if !rb.is_dynamic() || rb.gravity_scale() == 0.0 {
                continue;
            }
            for &c in rb.colliders() {
                let co = &self.world.colliders[c];
                if !co.is_enabled() || co.is_sensor() && !whole_rigs.contains(&handle) {
                    continue;
                }
                let mut parts = Vec::new();
                leaves(co.shape(), *co.position(), &mut parts);
                for (shape, pose) in parts {
                    let aabb = shape.compute_aabb(&pose);
                    let local = shape.compute_local_aabb();
                    let middle = pose * local.center();
                    if !self
                        .terrain
                        .water_levels(middle, aabb.mins.y, aabb.maxs.y, &mut levels)
                    {
                        continue;
                    }
                    let Some(share) = solid::share(shape, pose, &levels) else {
                        continue;
                    };
                    let whole = shape.mass_properties(1.0);
                    let turn = Mat3::from_quat(pose.rotation);
                    let half = local.half_extents();
                    let center = pose * whole.local_com;
                    let lean = solid::lean(middle, turn, half, &levels);
                    let mut held_back = drag(shape, turn, half) * share;
                    if shape.as_cuboid().is_some() {
                        let sinking = rb.velocity_at_point(center).y < 0.0;
                        let vertical = leading_share(share, sinking) / share;
                        held_back = Mat3::from_diagonal(Vec3::new(1.0, vertical, 1.0)) * held_back;
                    }
                    wetted.push(Wetted {
                        body: handle,
                        lift: -gravity * (WATER_DENSITY * whole.mass() * share),
                        lift_at: center + lean,
                        drag: held_back,
                        drag_at: center,
                    });
                }
            }
        }
        self.push_wetted(&wetted, h);
    }

    fn push_wetted(&mut self, wetted: &[Wetted], h: f32) {
        for of_body in wetted.chunk_by(|a, b| a.body == b.body) {
            let Some(rb) = self.world.bodies.get_mut(of_body[0].body) else {
                continue;
            };
            let total: Mat3 = of_body.iter().fold(Mat3::ZERO, |sum, w| sum + w.drag);
            let rate = total.x_axis.x.max(total.y_axis.y).max(total.z_axis.z);
            let step = rate * h / rb.mass().max(f32::MIN_POSITIVE);
            let held = if step > 1e-4 {
                (1.0 - (-step).exp()) / step
            } else {
                1.0
            };
            let steered = rb.locked_axes().contains(LockedAxes::ROTATION_LOCKED_X);
            for w in of_body {
                let mut drag = -(w.drag * rb.velocity_at_point(w.drag_at)) * held;
                if steered {
                    (drag.x, drag.z) = (0.0, 0.0);
                }
                rb.add_force_at_point(w.lift, w.lift_at, false);
                rb.add_force_at_point(drag, w.drag_at, false);
            }
            self.forced.push(of_body[0].body);
        }
    }
}

fn leading_share(share: f32, sinking: bool) -> f32 {
    let lower = share * 2.0;
    let half = if sinking { lower } else { lower - 1.0 };
    half.clamp(0.0, 1.0)
}

fn drag(shape: &dyn Shape, turn: Mat3, half: Vec3) -> Mat3 {
    let faces = Vec3::new(half.y * half.z, half.x * half.z, half.x * half.y) * 4.0;
    let round = match shape.as_typed_shape() {
        TypedShape::Ball(_) => Vec3::splat(ROUND_SHARE),
        TypedShape::Cylinder(_) => Vec3::new(1.0, ROUND_SHARE, 1.0),
        _ => Vec3::ONE,
    };
    turn * Mat3::from_diagonal(faces * round * WATER_DRAG * WATER_DENSITY) * turn.transpose()
}
