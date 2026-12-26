//! A Position chain of three joints held in a straight line with its target
//! on that line, which Studio folds along the line instead of bending
//! (docs/behavior/characters/ik-control.md).

use glam::{Quat, Vec3};
use rook_dom::{Dom, InstanceId};
use rook_types::CFrame;

use super::{Limb, POSITION, Poses, joint_frames, unposed_translations};

const ON_LINE: f32 = 1e-4;

/// Where the last step left the second pivot, the third pivot and the end
/// effector along the line, from the first pivot.
#[derive(Debug, Clone)]
pub(super) struct Fold {
    joints: Vec<InstanceId>,
    lengths: [f32; 3],
    at: [f32; 3],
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

/// One pass toward the joint root and back, and the way the last segment
/// then points.
fn pass([a, b, c]: [f32; 3], [x, y, z]: [f32; 3], target: f32) -> ([f32; 3], f32) {
    let direction = side(y - x, side(z - y, 0.0));
    let goal = target - c * direction;
    let back = side(goal - x, direction);
    let x = a * side(goal + b * side(x - goal, 0.0), 0.0);
    let y = x + b * side(goal - x, 0.0);
    let last = side(y - x, back);
    ([x, y, y + c * last], last)
}

/// The limb folded one step further toward `target`, or None when this is
/// not a straight chain the rule covers.
pub(super) fn solve(
    dom: &Dom,
    control: InstanceId,
    limb: &Limb,
    poses: &Poses,
    target: Vec3,
    weight: f32,
    fold: &mut Option<Fold>,
) -> Option<Limb> {
    let kept = fold.take();
    let offset = dom
        .cframe_property(control, "EndEffectorOffset")
        .unwrap_or(CFrame::IDENTITY);
    let pole = dom
        .ref_property(control, "Pole")
        .filter(|&p| !dom.is_destroyed(p));
    let untouched = limb.joints.iter().all(|joint| {
        let animated = poses.animated.get(joint);
        animated.is_none_or(|&pose| pose == CFrame::IDENTITY)
            && poses.current.get(joint) == animated
    });
    if dom.enum_property(control, "Type") != Some(POSITION)
        || limb.joints.len() != 3
        || weight < 1.0
        || offset != CFrame::IDENTITY
        || pole.is_some()
        || !untouched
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
    let now = Limb::of(
        dom,
        control,
        &unposed_translations(dom, &limb.joints, poses),
    )?;
    let held = [
        now.turns_about(dom, 1) - root,
        now.turns_about(dom, 2) - root,
        now.effector.position - root,
    ];
    if !(lengths.iter().all(|&length| length > ON_LINE)
        && arms.iter().chain(&held).all(|&arm| off(arm) <= ON_LINE)
        && off(to_target) <= ON_LINE)
    {
        return None;
    }
    let from = kept
        .filter(|kept| {
            kept.joints == limb.joints
                && (0..3).all(|i| (kept.lengths[i] - lengths[i]).abs() <= ON_LINE)
        })
        .map_or([a, ab, abc], |kept| kept.at);
    let (at, last) = pass(lengths, from, to_target.dot(axis));
    let [x, y, _] = at;
    let first = side(x, 1.0);
    if first < 0.0 {
        flip(dom, &mut posed, 0, axis);
    }
    if last != first {
        flip(dom, &mut posed, 1, axis);
    }
    slide(&mut posed, 1, axis * (x - first * lengths[0]));
    slide(&mut posed, 2, axis * (y - x - last * lengths[1]));
    *fold = Some(Fold {
        joints: limb.joints.clone(),
        lengths,
        at,
    });
    Some(posed)
}

/// Turn everything past `joint` half way round, about the joint frame's Z
/// axis where that crosses the line.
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
