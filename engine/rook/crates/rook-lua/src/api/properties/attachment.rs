//! An Attachment's properties that are views of its `CFrame` (creator-docs
//! Attachment): `Position`, `Orientation`, `Axis` and `SecondaryAxis` in
//! its part's space, and the `World` ones in the world's. Setting one sets
//! the `CFrame`, which lights, sounds and effects under it follow.

use super::*;

fn part_frame(w: &World, id: InstanceId) -> CFrame {
    match w.dom.parent(id) {
        Some(p) if w.dom.is_a(p, "BasePart") => cframe(w, p),
        Some(p) if w.dom.is_a(p, "Attachment") => part_frame(w, p) * cframe(w, p),
        _ => CFrame::IDENTITY,
    }
}

fn transformed_world(w: &World, id: InstanceId) -> CFrame {
    let mut pose = CFrame::IDENTITY;
    let mut at = Some(id);
    while let Some(current) = at.filter(|&a| w.dom.is_a(a, "Attachment")) {
        let mut local = cframe(w, current);
        if w.dom.is_a(current, "Bone")
            && let Some(transform) = w.dom.cframe_property(current, "Transform")
        {
            local = local * transform;
        }
        pose = local * pose;
        at = w.dom.parent(current);
    }
    match at.filter(|&p| w.dom.is_a(p, "BasePart")) {
        Some(part) => {
            pose.position *= mesh_scale(w, part);
            cframe(w, part) * pose
        }
        None => pose,
    }
}

fn mesh_scale(w: &World, part: InstanceId) -> glam::Vec3 {
    let size = w.dom.vector3_property(part, "Size");
    match (size, w.dom.vector3_property(part, "InitialSize")) {
        (Some(size), Some(initial))
            if w.dom.is_a(part, "MeshPart") && initial.min_element() > 0.0 =>
        {
            size / initial
        }
        _ => glam::Vec3::ONE,
    }
}

pub(super) fn get(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    if name == "TransformedWorldCFrame" && w.dom.is_a(id, "Bone") {
        return Some(Value::CFrame(transformed_world(w, id)));
    }
    let local = cframe(w, id);
    let (c, view) = match name.strip_prefix("World") {
        Some(view) => (part_frame(w, id) * local, view),
        None => (local, name),
    };
    let v = |v: glam::Vec3| Some(Value::Vector3(Vector3(v)));
    match view {
        "Position" => v(c.position),
        "Orientation" => Some(Value::Vector3(signed(orientation(&c), &c, false))),
        "Rotation" => Some(Value::Vector3(signed(rotation(&c), &c, true))),
        "Axis" => v(c.rotation.x_axis),
        "SecondaryAxis" => v(c.rotation.y_axis),
        "CFrame" if name == "WorldCFrame" => Some(Value::CFrame(c)),
        _ => None,
    }
}

fn signed(seen: Vector3, c: &CFrame, rotation: bool) -> Vector3 {
    let [.., r01, r02, _, _, r12, _, _, _] = c.components();
    if rotation && r02.abs() > 1.0 - 1e-6 {
        return seen;
    }
    let of = |angle: f32, element: f32| {
        if angle == 0.0 && element == 0.0 {
            -element
        } else {
            angle
        }
    };
    let z = if rotation {
        of(seen.z(), r01)
    } else {
        seen.z()
    };
    Vector3::new(of(seen.x(), r12), seen.y(), z)
}

fn column(name: &str) -> Option<(usize, f32)> {
    match name {
        "AttachmentRight" => Some((0, 1.0)),
        "AttachmentUp" => Some((1, 1.0)),
        "AttachmentForward" => Some((2, -1.0)),
        _ => None,
    }
}

pub(super) fn point_axis(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    let (at, sign) = column(name)?;
    let point = w.dom.cframe_property(id, "AttachmentPoint");
    let rotation = point.unwrap_or(CFrame::IDENTITY).rotation;
    Some(Value::Vector3(Vector3(rotation.col(at) * sign)))
}

pub(super) fn set_point_axis(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Result<(), DomError>> {
    let ((at, sign), Value::Vector3(v)) = (column(name)?, value) else {
        return None;
    };
    let point = w.dom.cframe_property(id, "AttachmentPoint");
    let mut point = point.unwrap_or(CFrame::IDENTITY);
    *point.rotation.col_mut(at) = unit(v.0).unwrap_or(glam::Vec3::X) * sign;
    Some(set_named(w, id, "AttachmentPoint", Value::CFrame(point)))
}

pub(crate) fn set(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Result<(), DomError>> {
    let part = part_frame(w, id);
    let local = cframe(w, id);
    let world = part * local;
    let r = radians;
    let local = match (name, value) {
        ("Position", Value::Vector3(p)) => CFrame {
            position: p.0,
            ..local
        },
        ("Orientation", Value::Vector3(o)) => CFrame {
            rotation: CFrame::from_orientation(r(o.x()), r(o.y()), r(o.z())).rotation,
            ..local
        },
        ("Rotation", Value::Vector3(o)) => CFrame {
            rotation: angles(o.0),
            ..local
        },
        ("WorldRotation", Value::Vector3(o)) => {
            let rotation = angles(o.0);
            part.inverse() * CFrame { rotation, ..world }
        }
        ("WorldPosition", Value::Vector3(p)) => {
            part.inverse()
                * CFrame {
                    position: p.0,
                    ..world
                }
        }
        ("WorldOrientation", Value::Vector3(o)) => {
            let rotation = CFrame::from_orientation(r(o.x()), r(o.y()), r(o.z())).rotation;
            part.inverse() * CFrame { rotation, ..world }
        }
        ("CFrame", Value::CFrame(c)) => *c,
        ("Transform", Value::CFrame(c)) if w.dom.is_a(id, "Bone") => {
            return Some(set_named(w, id, name, Value::CFrame(c.bone_rigid())));
        }
        ("WorldCFrame", Value::CFrame(c)) => part.inverse() * *c,
        ("Axis" | "WorldAxis", Value::Vector3(v)) => {
            let direction = if name == "Axis" {
                v.0
            } else {
                part.rotation.transpose() * unit(v.0).unwrap_or(v.0)
            };
            let Some(rotation) = axis_rotation(local.rotation, direction) else {
                return Some(Ok(()));
            };
            CFrame { rotation, ..local }
        }
        ("SecondaryAxis" | "WorldSecondaryAxis", Value::Vector3(v)) => {
            let direction = if name == "SecondaryAxis" {
                v.0
            } else {
                part.rotation.transpose() * v.0
            };
            let Some(rotation) = secondary_rotation(local.rotation, direction) else {
                return Some(Ok(()));
            };
            CFrame { rotation, ..local }
        }
        _ => return None,
    };
    let kept = if local.rotation.is_nan() {
        local
    } else {
        local.from_right_and_up()
    };
    Some(set_named(w, id, "CFrame", Value::CFrame(kept)))
}

fn angles(degrees: glam::Vec3) -> glam::Mat3 {
    if degrees.is_nan() {
        return glam::Mat3::NAN;
    }
    let r = radians(degrees.x);
    CFrame::angles(r, radians(degrees.y), radians(degrees.z)).rotation
}

/// A unit vector, or `None` for a zero, NaN or infinite direction.
pub(super) fn unit(v: glam::Vec3) -> Option<glam::Vec3> {
    let len = v.length();
    (len.is_finite() && len > 1e-6).then(|| v / len)
}

/// `v` projected onto the plane perpendicular to unit `normal` and
/// normalized, if it has a component there.
pub(super) fn project(v: glam::Vec3, normal: glam::Vec3) -> Option<glam::Vec3> {
    unit(v - normal * v.dot(normal))
}

/// Rotation with X along `axis`, Y re-projected from the old Y (as the
/// Creator Hub documents for Attachment.Axis). When the old Y is parallel,
/// the old Z is kept and Y becomes Z cross X (Studio: Axis +Y gives
/// SecondaryAxis -X). A NaN axis is stored as given and leaves Y and Z NaN
/// (Observed in Studio). Inference: a zero or infinite axis keeps the old
/// orientation.
fn axis_rotation(old: glam::Mat3, axis: glam::Vec3) -> Option<glam::Mat3> {
    if axis.is_nan() || old.y_axis.is_nan() {
        let x = if axis.is_nan() { axis } else { unit(axis)? };
        return Some(glam::Mat3::from_cols(x, glam::Vec3::NAN, glam::Vec3::NAN));
    }
    let x = unit(axis)?;
    let y = project(old.y_axis, x).or_else(|| unit(old.z_axis.cross(x)))?;
    let z = x.cross(y).normalize();
    Some(glam::Mat3::from_cols(x, z.cross(x), z))
}

/// Rotation with X kept, Y projected onto the plane perpendicular to X
/// (Attachment.SecondaryAxis). Inference: a direction parallel to X keeps
/// the old Y.
fn secondary_rotation(old: glam::Mat3, axis: glam::Vec3) -> Option<glam::Mat3> {
    if axis.is_nan() {
        return Some(glam::Mat3::from_cols(
            old.x_axis,
            glam::Vec3::NAN,
            glam::Vec3::NAN,
        ));
    }
    let x = unit(old.x_axis)?;
    let y = project(axis, x).or_else(|| project(old.y_axis, x))?;
    let z = x.cross(y).normalize();
    Some(glam::Mat3::from_cols(x, y, z))
}
