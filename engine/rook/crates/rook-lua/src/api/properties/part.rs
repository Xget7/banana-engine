//! BasePart placement: CFrame reads and writes, and the Position,
//! Orientation and Rotation views of it.

use std::sync::LazyLock;

use rook_dom::{Dom, DomError, InstanceId};
use rook_physics::assembly::{self, Assembly, Placing};
use rook_physics::{geometry, joints};
use rook_reflection::PropertyId;
use rook_types::{CFrame, PartShape, Value, Vector3};

use crate::api::methods::physics::geometry_offset;
use crate::runtime::world::World;
pub(crate) fn cframe(w: &World, id: InstanceId) -> CFrame {
    w.dom
        .cframe_property(id, "CFrame")
        .unwrap_or(CFrame::IDENTITY)
}

/// [`cframe`] of a BasePart, by id.
pub(crate) fn part_cframe(w: &World, part: InstanceId) -> CFrame {
    (w.dom)
        .read_property(part, part_ids().cframe, Value::as_cframe)
        .unwrap_or(CFrame::IDENTITY)
}

/// BasePart's class and the properties model moves read of every part,
/// resolved once: those walk every part of a model, often every frame.
pub(crate) struct PartIds {
    pub(crate) class: rook_reflection::ClassId,
    pub(crate) cframe: PropertyId,
    pub(crate) size: PropertyId,
}

pub(crate) fn part_ids() -> &'static PartIds {
    static IDS: LazyLock<PartIds> = LazyLock::new(|| {
        let db = rook_reflection::database();
        let class = db.class_by_name("BasePart").expect("BasePart").id;
        let id = |name| db.find_canonical_property(class, name).expect(name).id;
        PartIds {
            class,
            cframe: id("CFrame"),
            size: id("Size"),
        }
    });
    &IDS
}

pub(super) fn derived(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    use rook_physics::contacts::materials;
    let dom = &w.dom;
    Some(match name {
        "ExtentsCFrame" => {
            let mut frame = cframe(w, id);
            if let Some(offset) = geometry_offset(dom, id) {
                frame.position = frame.point_to_world_space(Vector3(offset)).0;
            }
            Value::CFrame(frame)
        }
        "ExtentsSize" => {
            let shape = PartShape::of(dom.class_name(id), dom.enum_property(id, "Shape"));
            let size = dom.vector3_property(id, "Size")?;
            Value::Vector3(Vector3(shape.extent(size).max(glam::Vec3::splat(0.05))))
        }
        "Mass" => Value::Float32(w.physics.part_mass(dom, id)),
        "CenterOfMass" => Value::Vector3(Vector3(w.physics.local_center_of_mass(dom, id))),
        "CurrentPhysicalProperties" => {
            Value::PhysicalProperties(materials::of_part(dom, id).into())
        }
        "SpecificGravity" => Value::Float32(materials::specific_gravity(
            dom.enum_property(id, "Material")?,
        )),
        "ResizeIncrement" => Value::Int32(geometry::resize_increment(dom, id)),
        "ResizeableFaces" => Value::Faces(geometry::resizeable_faces(dom, id)),
        _ => return None,
    })
}

/// `CollisionFidelity`: Studio works it out from the saved geometry, and a
/// value in the file means nothing (observed in Studio 0.746).
pub(super) fn saved_fidelity(dom: &Dom, id: InstanceId) -> u32 {
    const BOX: u32 = 2;
    if dom.is_a(id, "MeshPart")
        && matches!(
            dom.property_id(id, "MeshContent").and_then(|key| dom.property(id, key)),
            Some(Value::Content(content)) if content.as_object().is_some()
                || content.as_uri().is_some_and(|uri| uri.starts_with(rook_dom::OPAQUE_CONTENT_PREFIX))
        )
        && let Some(fidelity) = dom.enum_property(id, "CollisionFidelity")
    {
        return fidelity;
    }
    rook_physics::saved_blob(dom, id)
        .and_then(|bytes| rook_content::decode::mesh::union::physics::fidelity(&bytes).ok())
        .unwrap_or(BOX)
}

/// Set a part's CFrame as a script does: its assembly moves with it.
pub(crate) fn set_cframe(w: &mut World, id: InstanceId, c: CFrame) -> Result<(), DomError> {
    assembly::move_part(&mut w.dom, id, c)
}

/// Move one part on its own, as setting Position, Orientation or Rotation
/// does: its joints are rewritten to hold it where it now is (observed).
pub(super) fn set_cframe_alone(w: &mut World, id: InstanceId, c: CFrame) -> Result<(), DomError> {
    let pid = w.dom.property_id(id, "CFrame").ok_or(DomError::Stale)?;
    w.dom
        .set_property(id, pid, Value::CFrame(c.written().rigid()))?;
    joints::reseat(&mut w.dom, id)
}

pub(super) fn set_placement(w: &mut World, id: InstanceId, c: CFrame) -> Result<(), DomError> {
    match Assembly::placing(&w.dom, id) {
        Placing::Alone => set_cframe_alone(w, id, c),
        Placing::Assembly => set_cframe(w, id, c),
        Placing::Nothing => Ok(()),
    }
}

/// In degrees, with no negative zeros: a new part's `Orientation` and
/// `Rotation` read `0, 0, 0` where `CFrame:ToOrientation()` gives `-0`
/// (observed, Studio 0.744).
pub(super) fn degrees(v: (f32, f32, f32)) -> Vector3 {
    let d = |a: f32| a.to_degrees() + 0.0;
    Vector3::new(d(v.0), d(v.1), d(v.2))
}

pub(super) fn radians(degrees: f32) -> f32 {
    degrees * std::f32::consts::PI / 180.0
}

/// `Orientation`: degrees, applied in Y, X, Z order (Confirmed: creator-docs
/// BasePart.Orientation).
pub(super) fn orientation(c: &CFrame) -> Vector3 {
    if c.components()[8].is_nan() {
        return Vector3::new(-90.0, f32::NAN, 0.0);
    }
    degrees(c.to_orientation())
}

pub(super) fn half_turns_up(v: Vector3, c: &CFrame) -> Vector3 {
    let [.., r02, r10, _, _, _, _, _, _] = c.components();
    let up = |angle: f32, element: f32| if element == 0.0 { angle.abs() } else { angle };
    Vector3::new(v.x(), up(v.y(), r02), up(v.z(), r10))
}

/// `Rotation`: degrees, the XYZ Euler angles (Confirmed: creator-docs
/// BasePart.Rotation).
pub(super) fn rotation(c: &CFrame) -> Vector3 {
    if c.components()[5].is_nan() {
        return Vector3::new(f32::NAN, 90.0, 0.0);
    }
    let [.., r02, r10, r11, _, _, _, _] = c.components();
    if r02.abs() > 1.0 - 1e-6 {
        let x = (r02.signum() * r10).atan2(r11) + 0.0;
        return degrees((x, r02.signum() * std::f32::consts::FRAC_PI_2, 0.0));
    }
    degrees(c.to_euler_angles_xyz())
}
