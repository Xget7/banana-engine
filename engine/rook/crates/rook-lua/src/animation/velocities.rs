//! `Animator:ApplyJointVelocities`: the relative linear and angular
//! velocities a Motor6D's playing animation gives Part1, transferred to
//! Part1's assembly in the order the joints are given (creator-docs
//! Animator). Supported for Motor6D joints only; AnimationConstraint and
//! animation graphs are not implemented in Rook.

use glam::{Mat3, Quat, Vec3};
use rook_dom::{Dom, InstanceId};
use rook_physics::Physics;
use rook_physics::assembly::{Assembly, set_velocity, velocity_at_position};
use rook_types::CFrame;

use super::Animations;
use super::animator::joint_pose;

/// Real-time step over which the animation's pose derivative is taken.
/// Small enough to follow easing curves closely and large enough for the
/// f32 CFrame rotation to resolve an axis.
const SAMPLE: f64 = 1.0 / 240.0;

/// Apply velocities for every Motor6D in `motors`, in order. A motor whose
/// parts are still one assembly is skipped: the caller must detach or
/// disable the rigid joint first (creator-docs Animator).
pub(crate) fn apply(
    dom: &mut Dom,
    physics: &Physics,
    a: &Animations,
    animator: InstanceId,
    motors: &[InstanceId],
) {
    if dom.is_destroyed(animator) {
        return;
    }
    for &motor in motors {
        if dom.is_destroyed(motor) || !dom.is_a(motor, "Motor6D") {
            continue;
        }
        let (Some(part0), Some(part1)) = (
            dom.ref_property(motor, "Part0"),
            dom.ref_property(motor, "Part1"),
        ) else {
            continue;
        };
        if part0 == part1
            || dom.is_destroyed(part0)
            || dom.is_destroyed(part1)
            || !dom.is_a(part0, "BasePart")
            || !dom.is_a(part1, "BasePart")
            || same_assembly(dom, part0, part1)
        {
            continue;
        }
        let (Some(p0_cf), Some(p1_cf)) = (
            dom.cframe_property(part0, "CFrame"),
            dom.cframe_property(part1, "CFrame"),
        ) else {
            continue;
        };
        let (part0_name, part1_name) = (dom.name(part0), dom.name(part1));
        let Some(current) = joint_pose(dom, a, animator, part0_name, part1_name, 0.0) else {
            continue;
        };
        let Some(next) = joint_pose(dom, a, animator, part0_name, part1_name, SAMPLE) else {
            continue;
        };
        let c0 = dom.cframe_property(motor, "C0").unwrap_or(CFrame::IDENTITY);
        let c1 = dom.cframe_property(motor, "C1").unwrap_or(CFrame::IDENTITY);
        let angle = dom.float_property(motor, "CurrentAngle").unwrap_or(0.0);
        let turn = CFrame::angles(0.0, 0.0, angle);
        let m0 = c0 * current * turn * c1.inverse();
        let m1 = c0 * next * turn * c1.inverse();
        let dt = SAMPLE as f32;
        let relative_linear = (m1.position - m0.position) / dt;
        let relative_angular = rotation_vector(m1.rotation * m0.rotation.transpose()) / dt;
        let v0 = velocity_at_position(dom, physics, part0, p1_cf.position);
        let w0 = dom
            .vector3_property(part0, "AssemblyAngularVelocity")
            .unwrap_or(Vec3::ZERO);
        let v1_origin = v0 + p0_cf.rotation * relative_linear;
        let w1 = w0 + p0_cf.rotation * relative_angular;
        let center =
            Assembly::of(dom, part1).map_or(p1_cf.position, |asm| asm.center_of_mass(dom, physics));
        let v1_com = v1_origin - w1.cross(center - p1_cf.position);
        if !v1_com.is_finite() || !w1.is_finite() {
            continue;
        }
        rook_dom::ignore_stale(set_velocity(dom, part1, "AssemblyLinearVelocity", v1_com));
        rook_dom::ignore_stale(set_velocity(dom, part1, "AssemblyAngularVelocity", w1));
    }
}

/// Whether the two parts are joined into one assembly by active rigid
/// joints (in Workspace; parts outside it are separate).
fn same_assembly(dom: &Dom, part0: InstanceId, part1: InstanceId) -> bool {
    match (Assembly::of(dom, part0), Assembly::of(dom, part1)) {
        (Some(a), Some(b)) => a.root() == b.root(),
        _ => false,
    }
}

/// The axis-angle rotation vector of a small rotation matrix.
fn rotation_vector(delta: Mat3) -> Vec3 {
    let q = Quat::from_mat3(&delta).normalize();
    let q = if q.w < 0.0 { -q } else { q };
    let v = Vec3::new(q.x, q.y, q.z);
    let len = v.length();
    if len < 1e-8 {
        Vec3::ZERO
    } else {
        v / len * (2.0 * len.atan2(q.w))
    }
}
