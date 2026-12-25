use std::f32::consts::FRAC_PI_2;

use glam::Vec3;
use rapier3d::prelude::*;

const NO_LENGTH: f32 = 1.0e-6;

fn along(x: Vec3) -> Rotation {
    Rotation::from_rotation_arc(Vec3::X, x).normalize()
}

fn about(axis: Vec3, second: f32) -> [Rotation; 2] {
    let first = along(axis);
    [first, first * Rotation::from_rotation_x(second)]
}

fn unit(v: Vec3) -> Option<Vec3> {
    (v.length_squared() > NO_LENGTH * NO_LENGTH)
        .then(|| v.normalize())
        .filter(|v| v.is_finite())
}

pub(crate) fn square([f0, f1]: [Pose; 2]) -> [Rotation; 2] {
    let (y0, y1) = (f0.rotation * Vec3::Y, f1.rotation * Vec3::Y);
    let axis = unit(y0.cross(y1)).unwrap_or(f0.rotation * Vec3::X);
    about(axis, y0.angle_between(y1) - FRAC_PI_2)
}

pub(crate) fn bend([f0, f1]: [Pose; 2], axis: Vec3) -> [Rotation; 2] {
    let (x0, x1) = (f0.rotation * axis, f1.rotation * axis);
    let about_which = unit(x0.cross(x1)).unwrap_or_else(|| x0.any_orthonormal_vector());
    about(about_which, x0.angle_between(x1))
}

const IN_LINE: f32 = 1e-4;

pub(crate) fn line([f0, f1]: [Pose; 2]) -> [Rotation; 2] {
    let x = unit(f1.translation - f0.translation).unwrap_or(f0.rotation * Vec3::X);
    [along(x); 2]
}

pub(crate) fn rim([f0, f1]: [Pose; 2], angle: f32) -> [Rotation; 2] {
    let x = (f0.rotation * Vec3::X).normalize();
    let out = f1.translation - f0.translation;
    let across = out - x * out.dot(x);
    let side = unit(across).filter(|_| across.length() > out.length() * IN_LINE);
    if side.is_none() && out.dot(x) < 0.0 {
        return [along(out.normalize()); 2];
    }
    let side = side.unwrap_or(f0.rotation * Vec3::NEG_Y);
    let angle = angle.max(x.angle_between(out) - std::f32::consts::FRAC_PI_3);
    [along(x * angle.sin() - side * angle.cos()); 2]
}
