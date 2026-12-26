use glam::{Mat3, Quat, Vec3};
use rook_dom::{Dom, InstanceId};
use rook_types::CFrame;

use super::{Limb, POSITION, Poses, joint_frames};

const ON_LINE: f32 = 1e-4;

#[derive(Debug)]
pub(super) struct Bound {
    joints: Vec<InstanceId>,
    lengths: [f32; 3],
}

fn side(value: f32, otherwise: f32) -> f32 {
    if value > ON_LINE {
        1.0
    } else if value < -ON_LINE {
        -1.0
    } else {
        otherwise
    }
}

fn pass([a, b, c]: [f32; 3], [x, y, z]: [f32; 3], target: f32) -> ([f32; 3], f32) {
    let direction = side(z - y, 0.0);
    let goal = target - c * direction;
    let back = side(goal - x, direction);
    let x = a * side(goal + b * side(x - goal, 0.0), 0.0);
    let y = x + b * side(goal - x, 0.0);
    let last = side(y - x, back);
    ([x, y, y + c * last], last)
}

pub(super) fn solve(
    dom: &Dom,
    control: InstanceId,
    limb: &Limb,
    poses: &Poses,
    target: Vec3,
    weight: f32,
    bound: &mut Option<Bound>,
) -> Option<Limb> {
    let offset = dom
        .cframe_property(control, "EndEffectorOffset")
        .unwrap_or(CFrame::IDENTITY);
    let pole = dom
        .ref_property(control, "Pole")
        .filter(|&p| !dom.is_destroyed(p));
    let untouched = limb
        .joints
        .iter()
        .all(|joint| poses.current.get(joint) == poses.animated.get(joint));
    let animated = |joint: usize| {
        let posed = limb.joints.get(joint).and_then(|j| poses.animated.get(j));
        posed.copied().unwrap_or(CFrame::IDENTITY)
    };
    if dom.enum_property(control, "Type") != Some(POSITION)
        || limb.joints.len() != 3
        || (weight > 0.0 && weight < 1.0)
        || offset != CFrame::IDENTITY
        || pole.is_some()
        || !untouched
        || animated(0).position != Vec3::ZERO
        || animated(2).rotation != Mat3::IDENTITY
    {
        return None;
    }
    let mut transforms = poses.current.clone();
    transforms.extend(limb.joints.iter().map(|&joint| (joint, CFrame::IDENTITY)));
    let mut posed = Limb::of(dom, control, &transforms)?;
    let root = posed.turns_about(dom, 0);
    let arms = [
        posed.turns_about(dom, 1) - root,
        posed.turns_about(dom, 2) - root,
        posed.effector.position - root,
    ];
    let axis = arms[0].normalize_or_zero();
    let off = |arm: Vec3| (arm - axis * arm.dot(axis)).length();
    let [a, ab, abc] = arms.map(|arm| arm.dot(axis));
    let lengths = [a, ab - a, abc - ab];
    let to_target = target - root;
    let now = Limb::of(dom, control, poses.current)?;
    let last_left = [
        now.turns_about(dom, 1) - root,
        now.turns_about(dom, 2) - root,
        now.effector.position - root,
    ];
    if !(lengths.iter().all(|&length| length > ON_LINE)
        && arms
            .iter()
            .chain(&last_left)
            .all(|&arm| off(arm) <= ON_LINE)
        && off(to_target) <= ON_LINE)
    {
        return None;
    }
    if weight <= 0.0 {
        return Some(now);
    }
    let kept = bound
        .take()
        .filter(|kept| kept.joints == limb.joints)
        .unwrap_or_else(|| Bound {
            joints: limb.joints.clone(),
            lengths,
        });
    let from = last_left.map(|arm| arm.dot(axis));
    let ([x, y, _], last) = pass(kept.lengths, from, to_target.dot(axis));
    *bound = Some(kept);
    let first = side(x, 1.0);
    if first < 0.0 {
        flip(dom, &mut posed, 0, axis);
    }
    if last != first {
        flip(dom, &mut posed, 1, axis);
    }
    slide(&mut posed, 1, axis * (x - first * lengths[0]));
    slide(&mut posed, 2, axis * (y - x - last * lengths[1]));
    Some(posed)
}

fn flip(dom: &Dom, limb: &mut Limb, joint: usize, line: Vec3) {
    let (id, near) = (limb.joints[joint], limb.parts[joint]);
    let frame = (limb.held[joint + 1] * joint_frames(dom, id, near).1).rotation;
    let across = |v: Vec3| (v - line * v.dot(line)).try_normalize();
    let about = across(frame.z_axis)
        .or_else(|| across(frame.x_axis))
        .unwrap_or_else(|| line.any_orthonormal_vector());
    limb.turn(
        dom,
        joint,
        Quat::from_axis_angle(about, std::f32::consts::PI),
    );
}

fn slide(limb: &mut Limb, joint: usize, by: Vec3) {
    for held in &mut limb.held[joint + 1..] {
        held.position += by;
    }
    limb.wrist.position += by;
    limb.effector.position += by;
}
