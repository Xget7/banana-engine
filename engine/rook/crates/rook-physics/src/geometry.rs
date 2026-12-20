//! World-space part geometry and mechanics: closest surface points,
//! `BasePart:Resize`, and the torque/angular-acceleration conversions.

use glam::Vec3;
use rapier3d::parry::query as parry;
use rapier3d::utils::AngularInertiaOps;
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{CFrame, NormalId, Value, Vector3};

use crate::assembly::Assembly;
use crate::contacts::groups;
use crate::convert::pose_of;
use crate::joints;
use crate::query::Filter;
use crate::{Physics, shape};

/// The largest `Size` an axis of a part keeps (creator-docs BasePart.Size).
pub const MAX_PART_SIZE: f32 = 2048.0;
/// The smallest `Size` an axis of a part keeps (creator-docs BasePart.Size).
pub const MIN_PART_SIZE: f32 = shape::MIN_PART_SIZE;
/// The smallest change `Resize` makes on a truss (`TrussPart.ResizeIncrement`).
const TRUSS_RESIZE_INCREMENT: f32 = 2.0;
/// The smallest change `Resize` makes on every other part.
const PART_RESIZE_INCREMENT: f32 = 1.0;
/// How far two shapes must overlap to block a resize, matching
/// `query::overlaps::OVERLAP` for shapes that only meet.
const RESIZE_OVERLAP: f32 = 1.9e-4;

impl Physics {
    /// `BasePart:GetClosestPointOnSurface`: the nearest point on `part`'s
    /// real collision surface to `point`, or `point` itself when it's
    /// inside. `None` for geometry Rook doesn't model (Terrain).
    pub fn closest_point_on_surface(
        &mut self,
        dom: &Dom,
        part: InstanceId,
        point: Vec3,
    ) -> Option<Vec3> {
        if !shape::is_part(dom, part) {
            return None;
        }
        let (shape, pose) = shape::world_shape(dom, &mut self.saved, part)?;
        Some(shape.project_point(&pose, point, true).point)
    }

    /// `BasePart:Resize` and its deprecated `resize` alias: move one face by
    /// `delta_amount`, keeping the opposite face in place. Returns whether
    /// the part changed; a blocked or sub-increment resize leaves the DOM
    /// untouched.
    pub fn resize_part(
        &mut self,
        dom: &mut Dom,
        part: InstanceId,
        normal: NormalId,
        delta_amount: f64,
    ) -> Result<bool, DomError> {
        if !shape::is_part(dom, part) || !delta_amount.is_finite() {
            return Ok(false);
        }
        let truss = dom.class_name(part) == "TrussPart";
        let increment = if truss {
            TRUSS_RESIZE_INCREMENT
        } else {
            PART_RESIZE_INCREMENT
        };
        if delta_amount.abs() < f64::from(increment) {
            return Ok(false);
        }
        let delta = delta_amount as f32;
        if !delta.is_finite() {
            return Ok(false);
        }
        let Some(current_size) = dom.vector3_property(part, "Size") else {
            return Ok(false);
        };
        let current_cf = dom
            .cframe_property(part, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        if !current_size.is_finite()
            || !current_cf.position.is_finite()
            || !current_cf.rotation.is_finite()
        {
            return Ok(false);
        }
        let normal_vec = normal.normal();
        let axis = if normal_vec.x != 0.0 {
            0
        } else if normal_vec.y != 0.0 {
            1
        } else {
            2
        };
        let base_size = if truss {
            let size = rook_types::truss_size(current_size);
            let long = (0..3).find(|&i| size[i] != 2.0).unwrap_or(1);
            if axis != long {
                return Ok(false);
            }
            size
        } else {
            current_size
        };
        let old_axis = base_size[axis];
        let mut new_size = base_size;
        new_size[axis] = if truss {
            let mut candidate = base_size;
            candidate[axis] = old_axis + delta;
            rook_types::truss_size(candidate)[axis]
        } else {
            (old_axis + delta).clamp(MIN_PART_SIZE, MAX_PART_SIZE)
        };
        if !new_size.is_finite() {
            return Ok(false);
        }
        if truss {
            // Keep the other two axes at the truss's 2-stud cross section.
            new_size = rook_types::truss_size(new_size);
        }
        let actual = new_size[axis] - old_axis;
        if actual == 0.0 && new_size == current_size {
            return Ok(false);
        }
        let new_cf = CFrame {
            position: current_cf.position + current_cf.rotation * (normal_vec * (actual * 0.5)),
            rotation: current_cf.rotation,
        }
        .written()
        .orthonormalize();

        if dom.bool_property(part, "CanCollide").unwrap_or(true) && in_world(dom, part) {
            self.prepare(dom);
            if let Some((candidate, local)) =
                shape::local_shape_at(dom, &mut self.saved, part, new_size)
            {
                let pose = pose_of(&new_cf) * local;
                let filter = Filter {
                    group: Some(groups::part_group(dom, part)),
                    respect_can_collide: true,
                    ..Filter::default()
                };
                let hits = self.overlapping(
                    dom,
                    (&*candidate, pose, 0.0),
                    &filter,
                    1,
                    Some(part),
                    |_, collider| {
                        parry::contact(
                            &pose,
                            &*candidate,
                            collider.position(),
                            collider.shape(),
                            0.0,
                        )
                        .ok()
                        .flatten()
                        .is_some_and(|c| c.dist < -RESIZE_OVERLAP)
                    },
                );
                if !hits.is_empty() {
                    return Ok(false);
                }
            }
        }

        let size_property = dom.property_id(part, "Size").ok_or(DomError::Stale)?;
        let cframe_property = dom.property_id(part, "CFrame").ok_or(DomError::Stale)?;
        dom.set_property(part, size_property, Value::Vector3(Vector3(new_size)))?;
        dom.set_property(part, cframe_property, Value::CFrame(new_cf))?;
        joints::reseat(dom, part)?;
        Ok(true)
    }

    /// `BasePart:AngularAccelerationToTorque`: Euler's rotation equation
    /// `tau = I alpha + omega x (I omega)` in world space. A part outside
    /// Workspace's world or in an anchored assembly gets a vector of
    /// positive infinity.
    pub fn angular_acceleration_to_torque(
        &mut self,
        dom: &mut Dom,
        part: InstanceId,
        angular_acceleration: Vec3,
        angular_velocity: Vec3,
    ) -> Vec3 {
        const IMPOSSIBLE: Vec3 = Vec3::splat(f32::INFINITY);
        let Some(assembly) = Assembly::of(dom, part) else {
            return IMPOSSIBLE;
        };
        if assembly.anchored {
            return IMPOSSIBLE;
        }
        self.sync(dom);
        let Some(handle) = self.body_of(part) else {
            return IMPOSSIBLE;
        };
        let Some(body) = self.world.bodies.get(handle) else {
            return IMPOSSIBLE;
        };
        // Remote assemblies are kinematic on this peer. Rapier zeroes
        // solver inverse mass there, but the assembly retains its inertia.
        let inertia = body
            .mass_properties()
            .local_mprops
            .world_inv_inertia(body.rotation())
            .inverse();
        inertia * angular_acceleration + angular_velocity.cross(inertia * angular_velocity)
    }

    /// `BasePart:TorqueToAngularAcceleration`: the inverse of
    /// [`Physics::angular_acceleration_to_torque`], solving
    /// `alpha = I^-1 (tau - omega x (I omega))`. A part outside Workspace's
    /// world or in an anchored assembly gets zero.
    pub fn torque_to_angular_acceleration(
        &mut self,
        dom: &mut Dom,
        part: InstanceId,
        torque: Vec3,
        angular_velocity: Vec3,
    ) -> Vec3 {
        let Some(assembly) = Assembly::of(dom, part) else {
            return Vec3::ZERO;
        };
        if assembly.anchored {
            return Vec3::ZERO;
        }
        self.sync(dom);
        let Some(handle) = self.body_of(part) else {
            return Vec3::ZERO;
        };
        let Some(body) = self.world.bodies.get(handle) else {
            return Vec3::ZERO;
        };
        let inv_inertia = body
            .mass_properties()
            .local_mprops
            .world_inv_inertia(body.rotation());
        let inertia = inv_inertia.inverse();
        inv_inertia * (torque - angular_velocity.cross(inertia * angular_velocity))
    }
}

/// Whether `part` is in Workspace's simulated world.
fn in_world(dom: &Dom, part: InstanceId) -> bool {
    dom.find_service("Workspace")
        .is_some_and(|ws| shape::in_workspace_world(dom, ws, part))
}
