//! World-space part geometry and mechanics: closest surface points,
//! `BasePart:Resize`, and the torque/angular-acceleration conversions.

use glam::Vec3;
use rapier3d::parry::query as parry;
use rapier3d::utils::AngularInertiaOps;
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{CFrame, Faces, NormalId, Value, Vector3};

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
/// The smallest `deltaAmount` `Resize` acts on (creator-docs BasePart.ResizeIncrement:
/// 1, and 2 for a truss, though Studio 0.751 accepted a truss delta of 1).
const RESIZE_INCREMENT: f32 = 1.0;
/// How far two shapes must overlap to block a resize, matching
/// `query::overlaps::OVERLAP` for shapes that only meet.
const RESIZE_OVERLAP: f32 = 1.9e-4;

pub fn resize_increment(dom: &Dom, part: InstanceId) -> i32 {
    if dom.class_name(part) == "TrussPart" {
        2
    } else {
        RESIZE_INCREMENT as i32
    }
}

pub fn resizeable_faces(dom: &Dom, part: InstanceId) -> Faces {
    if dom.class_name(part) != "TrussPart" {
        return Faces::all();
    }
    let size = dom.vector3_property(part, "Size").unwrap_or_default();
    let (one, other) = if size.x > size.y && size.x >= size.z {
        (Faces::RIGHT, Faces::LEFT)
    } else if size.z > size.y {
        (Faces::BACK, Faces::FRONT)
    } else {
        (Faces::TOP, Faces::BOTTOM)
    };
    Faces::from_bits(one.bits() | other.bits()).unwrap_or(one)
}

impl Physics {
    pub fn local_center_of_mass(&self, dom: &Dom, part: InstanceId) -> Vec3 {
        self.part_center(dom, part, CFrame::IDENTITY)
    }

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
    /// `delta_amount`, keeping the opposite face in place while the size can
    /// follow, and moving the whole part by the requested delta when the size
    /// clamps (Studio 0.751). Returns whether the part changed; a blocked or
    /// sub-increment resize leaves the DOM untouched.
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
        if delta_amount.abs() < f64::from(RESIZE_INCREMENT) {
            return Ok(false);
        }
        let delta = delta_amount as f32;
        if !delta.is_finite() {
            return Ok(false);
        }
        let truss = dom.class_name(part) == "TrussPart";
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
        let mut new_size = current_size;
        if truss {
            // A truss stays a 2-stud cross section around its longest axis,
            // whichever face was resized.
            let mut candidate = current_size;
            candidate[axis] += delta;
            new_size = rook_types::truss_size(candidate);
        } else {
            new_size[axis] = (current_size[axis] + delta).clamp(MIN_PART_SIZE, MAX_PART_SIZE);
        }
        if !new_size.is_finite() {
            return Ok(false);
        }
        // Studio moves the part by half the requested delta even when the
        // size stops at a limit, so the moved face lands where asked.
        let new_cf = CFrame {
            position: current_cf.position + current_cf.rotation * (normal_vec * (delta * 0.5)),
            rotation: current_cf.rotation,
        }
        .written()
        .rigid();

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
