//! IKControl's chain and final-target queries
//! (docs/behavior/characters/ik-control.md).
//!
//! An IKControl names a ChainRoot and an EndEffector; the chain between them
//! follows the joints of the rig. The queries report the rig's current pose:
//! the parts and joints as they are. The final target is computed from the
//! Target, Offset, EndEffectorOffset and Weight properties, and SmoothTime
//! eases it with the documented critically damped spring. The animation step
//! also solves enabled two-joint chains, writing their Motor6D Transforms.

use std::cell::RefCell;
use std::rc::Rc;

use glam::{Mat3, Quat, Vec3};
use mlua::Lua;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, InstanceRef};
use rustc_hash::FxHashMap;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::world::World;
use crate::types::LCFrame;

/// `Enum.IKControlType.Rotation`, which turns the end effector without
/// moving it (creator-docs IKControlType).
const ROTATION: u32 = 2;

/// `Enum.IKControlType.LookAt`, which orients the chain at the target
/// instead of aligning the end effector to it (creator-docs IKControl.Type).
const LOOK_AT: u32 = 3;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "IKControl" {
        return None;
    }
    Some(match name {
        "GetChainCount" => chain_count,
        "GetChainLength" => chain_length,
        "GetNodeLocalCFrame" => node_local_cframe,
        "GetNodeWorldCFrame" => node_world_cframe,
        "GetRawFinalTarget" => raw_final_target,
        "GetSmoothedFinalTarget" => smoothed_final_target,
        _ => return None,
    })
}

fn chain_count(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let count = with_world(lua, |w| chain(w, this).len().saturating_sub(1));
    Outcome::ret(lua, count as f64)
}

fn chain_length(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let length = with_world(lua, |w| {
        let nodes = chain(w, this);
        let length = (nodes.windows(2))
            .map(|pair| {
                let a = node_cframe(&w.dom, pair[0]).position;
                let b = node_cframe(&w.dom, pair[1]).position;
                a.distance(b)
            })
            .sum::<f32>();
        if length == 0.0 { 0.0 } else { length }
    });
    Outcome::ret(lua, f64::from(length))
}

fn node_world_cframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = a.number(0)? as i64;
    let found = with_world(lua, |w| {
        let nodes = chain(w, this);
        index
            .checked_sub(1)
            .and_then(|i| usize::try_from(i).ok())
            .and_then(|i| nodes.get(i))
            .map(|&node| node_cframe(&w.dom, node))
    });
    Outcome::ret(lua, LCFrame(found.unwrap_or(CFrame::IDENTITY)))
}

fn node_local_cframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = a.number(0)? as i64;
    let found = with_world(lua, |w| {
        let nodes = chain(w, this);
        let i = index.checked_sub(1).and_then(|i| usize::try_from(i).ok())?;
        let node = *nodes.get(i)?;
        let local = match i.checked_sub(1).and_then(|parent| nodes.get(parent)) {
            Some(&parent) => node_cframe(&w.dom, parent).inverse() * node_cframe(&w.dom, node),
            None => CFrame::IDENTITY,
        };
        Some(local)
    });
    Outcome::ret(lua, LCFrame(found.unwrap_or(CFrame::IDENTITY)))
}

fn raw_final_target(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, LCFrame(with_world(lua, |w| raw_target(w, this))))
}

fn smoothed_final_target(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let states = states(lua);
    let value = with_world(lua, |w| {
        let raw = raw_target(w, this);
        let smooth_time = w.dom.number_property(this, "SmoothTime").unwrap_or(0.05);
        let now = w.scheduler.now();
        let mut states = states.borrow_mut();
        states.prune(&w.dom);
        states.ease(this, raw, smooth_time, now)
    });
    Outcome::ret(lua, LCFrame(value))
}

/// The nodes of `control`'s chain, from ChainRoot at index 1 to EndEffector,
/// or empty when it doesn't resolve to a chain.
fn chain(w: &World, control: InstanceId) -> Vec<InstanceId> {
    let dom = &w.dom;
    if dom.is_destroyed(control) {
        return Vec::new();
    }
    let (Some(root), Some(end)) = (
        dom.ref_property(control, "ChainRoot"),
        dom.ref_property(control, "EndEffector"),
    ) else {
        return Vec::new();
    };
    if dom.is_destroyed(root) || dom.is_destroyed(end) {
        return Vec::new();
    }
    let (Some(root_part), Some(end_part)) = (anchor_part(dom, root), anchor_part(dom, end)) else {
        return Vec::new();
    };
    if root_part == end_part {
        return if root == end {
            vec![root]
        } else {
            vec![root, end]
        };
    }
    let Some(mut parts) = part_path(dom, root_part, end_part) else {
        return Vec::new();
    };
    parts[0] = root;
    *parts.last_mut().expect("a part path has an end") = end;
    parts
        .into_iter()
        .filter(|&node| !dom.is_destroyed(node))
        .collect()
}

/// The part a chain endpoint stands on: a part itself, an Attachment's or
/// Bone's parent part, or a joint's Part1 (Inference: the joint moves its
/// Part1, so that is the node scripts name).
fn anchor_part(dom: &Dom, id: InstanceId) -> Option<InstanceId> {
    if dom.is_a(id, "BasePart") {
        return Some(id);
    }
    if dom.is_a(id, "Attachment") || dom.is_a(id, "Bone") {
        return dom.ancestors(id).find(|&p| dom.is_a(p, "BasePart"));
    }
    dom.ref_property(id, "Part1")
        .or_else(|| dom.ref_property(id, "Part0"))
        .filter(|&p| dom.is_a(p, "BasePart"))
}

/// The shortest chain of parts from `from` to `to` through the joints between
/// them, in order, or None when no joint path connects them.
fn part_path(dom: &Dom, from: InstanceId, to: InstanceId) -> Option<Vec<InstanceId>> {
    let mut links: FxHashMap<InstanceId, Vec<InstanceId>> = FxHashMap::default();
    for id in dom.descendants(topmost(dom, from)) {
        if dom.is_destroyed(id) {
            continue;
        }
        let (Some(p0), Some(p1)) = (dom.ref_property(id, "Part0"), dom.ref_property(id, "Part1"))
        else {
            continue;
        };
        if !dom.is_a(p0, "BasePart") || !dom.is_a(p1, "BasePart") {
            continue;
        }
        links.entry(p0).or_default().push(p1);
        links.entry(p1).or_default().push(p0);
    }
    let mut seen = FxHashMap::default();
    seen.insert(from, from);
    let mut queue = std::collections::VecDeque::from([from]);
    while let Some(part) = queue.pop_front() {
        if part == to {
            let mut path = vec![to];
            let mut at = to;
            while at != from {
                at = seen[&at];
                path.push(at);
            }
            path.reverse();
            return Some(path);
        }
        for &next in links.get(&part).into_iter().flatten() {
            if let std::collections::hash_map::Entry::Vacant(entry) = seen.entry(next) {
                entry.insert(part);
                queue.push_back(next);
            }
        }
    }
    None
}

/// The instance directly under the DataModel that holds `id`.
fn topmost(dom: &Dom, id: InstanceId) -> InstanceId {
    let mut at = id;
    while let Some(parent) = dom.parent(at) {
        if dom.parent(parent).is_none() {
            return parent;
        }
        at = parent;
    }
    at
}

/// The world CFrame of a chain node, target or end effector: a part's
/// CFrame, an Attachment's or Bone's world CFrame, a joint's frame on its
/// Part1, or a plain CFrame property.
fn node_cframe(dom: &Dom, id: InstanceId) -> CFrame {
    if dom.is_a(id, "BasePart") {
        return part_cframe(dom, id);
    }
    if dom.is_a(id, "Attachment") || dom.is_a(id, "Bone") {
        return local_in_world(dom, id);
    }
    if let Some(part) = dom.ref_property(id, "Part1") {
        let c1 = dom.cframe_property(id, "C1").unwrap_or(CFrame::IDENTITY);
        return part_cframe(dom, part) * c1;
    }
    if let Some(part) = dom.ref_property(id, "Part0") {
        let c0 = dom.cframe_property(id, "C0").unwrap_or(CFrame::IDENTITY);
        return part_cframe(dom, part) * c0;
    }
    dom.cframe_property(id, "CFrame")
        .unwrap_or(CFrame::IDENTITY)
}

/// An Attachment's or Bone's CFrame in the world, through its parent part or
/// parent Attachment or Bone.
fn local_in_world(dom: &Dom, id: InstanceId) -> CFrame {
    let local = dom
        .cframe_property(id, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    match dom.parent(id) {
        Some(parent) if dom.is_a(parent, "BasePart") => part_cframe(dom, parent) * local,
        Some(parent) if dom.is_a(parent, "Attachment") || dom.is_a(parent, "Bone") => {
            local_in_world(dom, parent) * local
        }
        _ => local,
    }
}

fn part_cframe(dom: &Dom, part: InstanceId) -> CFrame {
    dom.cframe_property(part, "CFrame")
        .unwrap_or(CFrame::IDENTITY)
}

/// The CFrame the solver aims at, before smoothing: the Target's world
/// CFrame with Offset and EndEffectorOffset applied, blended from the end
/// effector by Weight (clamped to 0..1). A LookAt control is oriented from
/// the end effector at the target. Identity without a Target.
fn raw_target(w: &World, control: InstanceId) -> CFrame {
    let Some(target) = w
        .dom
        .ref_property(control, "Target")
        .filter(|&t| !w.dom.is_destroyed(t))
    else {
        return CFrame::IDENTITY;
    };
    let offset = w
        .dom
        .cframe_property(control, "Offset")
        .unwrap_or(CFrame::IDENTITY);
    let effector_offset = w
        .dom
        .cframe_property(control, "EndEffectorOffset")
        .unwrap_or(CFrame::IDENTITY);
    let mut aim = node_cframe(&w.dom, target) * offset * effector_offset;
    let weight = w
        .dom
        .number_property(control, "Weight")
        .unwrap_or(1.0)
        .clamp(0.0, 1.0) as f32;
    let effector = w
        .dom
        .ref_property(control, "EndEffector")
        .filter(|&e| !w.dom.is_destroyed(e))
        .map(|e| node_cframe(&w.dom, e));
    if w.dom.enum_property(control, "Type").unwrap_or(0) == LOOK_AT
        && let Some(effector) = effector
    {
        aim = CFrame {
            position: aim.position,
            rotation: CFrame::look_at(effector.position, aim.position, Vec3::Y).rotation,
        };
    }
    effector.map_or(aim, |effector| effector.lerp(aim, weight))
}

/// One control's spring state for GetSmoothedFinalTarget.
#[derive(Debug, Clone, Copy)]
struct Spring {
    time: f64,
    value: CFrame,
    velocity: Vec3,
    angular: Vec3,
}

/// Smoothed targets by IKControl, kept in this Lua state (no World field is
/// needed; entries for destroyed controls are pruned on use).
#[derive(Debug, Default)]
struct States {
    springs: FxHashMap<u64, Spring>,
}

type State = Rc<RefCell<States>>;

fn states(lua: &Lua) -> State {
    if let Some(state) = lua.app_data_ref::<State>() {
        return state.clone();
    }
    let state = State::default();
    lua.set_app_data(state.clone());
    state
}

impl States {
    fn prune(&mut self, dom: &Dom) {
        self.springs
            .retain(|&key, _| dom.get(InstanceId::from_ref(InstanceRef(key))).is_some());
    }

    /// The smoothed target of `control` at `now`, easing `raw` over
    /// `smooth_time` seconds with a critically damped spring. The first call
    /// starts at `raw`, and a zero SmoothTime returns `raw`.
    fn ease(&mut self, control: InstanceId, raw: CFrame, smooth_time: f64, now: f64) -> CFrame {
        let key = control.to_ref().0;
        let Some(mut spring) = self.springs.get(&key).copied() else {
            self.springs.insert(
                key,
                Spring {
                    time: now,
                    value: raw,
                    velocity: Vec3::ZERO,
                    angular: Vec3::ZERO,
                },
            );
            return raw;
        };
        if smooth_time <= 0.0 {
            spring = Spring {
                time: now,
                value: raw,
                velocity: Vec3::ZERO,
                angular: Vec3::ZERO,
            };
            self.springs.insert(key, spring);
            return raw;
        }
        let dt = now - spring.time;
        if dt <= 0.0 {
            return spring.value;
        }
        spring.time = now;
        let omega = (2.0 / smooth_time) as f32;
        let dt = dt as f32;
        let decay = (-omega * dt).exp();
        let position = spring_axis(
            spring.value.position,
            raw.position,
            &mut spring.velocity,
            omega,
            dt,
            decay,
        );
        let mut error = (Quat::from_mat3(&spring.value.rotation)
            * Quat::from_mat3(&raw.rotation).inverse())
        .normalize();
        if error.w < 0.0 {
            error = Quat::from_xyzw(-error.x, -error.y, -error.z, -error.w);
        }
        let (axis, angle) = error.to_axis_angle();
        let turned = spring_axis(
            Vec3::ZERO,
            axis * angle,
            &mut spring.angular,
            omega,
            dt,
            decay,
        );
        let rotation = Quat::from_scaled_axis(turned) * Quat::from_mat3(&raw.rotation);
        spring.value = CFrame {
            position,
            rotation: glam::Mat3::from_quat(rotation.normalize()),
        };
        self.springs.insert(key, spring);
        spring.value
    }
}

/// One exact step of a critically damped spring whose target is fixed for
/// `dt`, returning the new point and updating `velocity`.
fn spring_axis(
    value: Vec3,
    target: Vec3,
    velocity: &mut Vec3,
    omega: f32,
    dt: f32,
    decay: f32,
) -> Vec3 {
    let change = value - target;
    let push = *velocity + change * omega;
    *velocity = (*velocity - push * omega * dt) * decay;
    target + (change + push * dt) * decay
}

/// Solve the two-joint IKControls under `animator`'s Humanoid or
/// AnimationController after it posed its rig, highest Priority last, and
/// return the Motor6Ds to write with their new Transform.
pub(crate) fn solve(dom: &Dom, animator: InstanceId) -> Vec<(InstanceId, CFrame)> {
    if dom.is_destroyed(animator) {
        return Vec::new();
    }
    let Some(holder) = dom.parent(animator) else {
        return Vec::new();
    };
    if !dom.is_a(holder, "Humanoid") && !dom.is_a(holder, "AnimationController") {
        return Vec::new();
    }
    let mut controls: Vec<(i64, InstanceId)> = (dom.children(holder).iter().copied())
        .filter(|&id| !dom.is_destroyed(id) && dom.is_a(id, "IKControl"))
        .map(|id| {
            (
                dom.number_property(id, "Priority").unwrap_or(0.0) as i64,
                id,
            )
        })
        .collect();
    controls.sort_by_key(|&(priority, _)| priority);
    let mut writes = Vec::new();
    for (_, control) in controls {
        writes.extend(solve_control(dom, control));
    }
    writes
}

fn solve_control(dom: &Dom, control: InstanceId) -> Vec<(InstanceId, CFrame)> {
    if dom.is_destroyed(control) || !dom.bool_property(control, "Enabled").unwrap_or(true) {
        return Vec::new();
    }
    let weight = (dom.number_property(control, "Weight").unwrap_or(1.0)).clamp(0.0, 1.0) as f32;
    let (Some(root), Some(end), Some(target)) = (
        dom.ref_property(control, "ChainRoot"),
        dom.ref_property(control, "EndEffector"),
        dom.ref_property(control, "Target"),
    ) else {
        return Vec::new();
    };
    if dom.is_destroyed(root) || dom.is_destroyed(end) || dom.is_destroyed(target) {
        return Vec::new();
    }
    let (Some(root_part), Some(end_part)) = (anchor_part(dom, root), anchor_part(dom, end)) else {
        return Vec::new();
    };
    let Some(path) = part_path(dom, root_part, end_part) else {
        return Vec::new();
    };
    if path.len() != 3 {
        return Vec::new();
    }
    let (Some(first), Some(second)) = (
        joint_between(dom, path[0], path[1]),
        joint_between(dom, path[1], path[2]),
    ) else {
        return Vec::new();
    };
    if !dom.is_a(first, "Motor6D") || !dom.is_a(second, "Motor6D") {
        return Vec::new();
    }
    let offset = dom
        .cframe_property(control, "Offset")
        .unwrap_or(CFrame::IDENTITY);
    let effector_offset = dom
        .cframe_property(control, "EndEffectorOffset")
        .unwrap_or(CFrame::IDENTITY);
    let aim = node_cframe(dom, target) * offset * effector_offset;
    let effector = node_cframe(dom, end);
    let goal = effector.lerp(aim, weight);
    let pole = dom
        .ref_property(control, "Pole")
        .filter(|&p| !dom.is_destroyed(p))
        .map(|p| node_cframe(dom, p).position);
    let kind = dom.enum_property(control, "Type").unwrap_or(0);
    let (root_cf, mid_cf, end_cf) = (
        part_cframe(dom, path[0]),
        part_cframe(dom, path[1]),
        part_cframe(dom, path[2]),
    );
    let (c0_first, c1_first) = joint_frames(dom, first);
    let (c0_second, c1_second) = joint_frames(dom, second);
    let pivot_first = root_cf * c0_first;
    let pivot_second = mid_cf * c0_second;
    let mut mid_new = mid_cf;
    let mut end_new = end_cf;
    if kind != ROTATION {
        let Some((joint_at, end_at)) = two_bone(
            pivot_first.position,
            pivot_second.position,
            effector.position,
            goal.position,
            pole,
        ) else {
            return Vec::new();
        };
        let turn_first = arc(
            pivot_second.position - pivot_first.position,
            joint_at - pivot_first.position,
        );
        mid_new = turned_about(mid_cf, pivot_first.position, turn_first);
        let pivot_second_new = mid_new * c0_second;
        let reached =
            pivot_first.position + turn_first * (effector.position - pivot_first.position);
        let turn_second = arc(
            reached - pivot_second_new.position,
            end_at - pivot_second_new.position,
        );
        end_new = turned_about(
            turned_about(end_cf, pivot_first.position, turn_first),
            pivot_second_new.position,
            turn_second,
        );
    }
    match kind {
        ROTATION => {
            mid_new = mid_cf;
            end_new = CFrame {
                position: end_cf.position,
                rotation: goal.rotation,
            };
        }
        LOOK_AT => {
            end_new.rotation = CFrame::look_at(end_new.position, goal.position, Vec3::Y).rotation;
        }
        0 => end_new.rotation = goal.rotation,
        _ => {}
    }
    let mut writes = Vec::new();
    if kind != ROTATION {
        writes.push((first, (root_cf * c0_first).inverse() * mid_new * c1_first));
    }
    writes.push((
        second,
        (mid_new * c0_second).inverse() * end_new * c1_second,
    ));
    writes
        .into_iter()
        .filter(|(_, transform)| transform.position.is_finite() && transform.rotation.is_finite())
        .collect()
}

fn joint_frames(dom: &Dom, joint: InstanceId) -> (CFrame, CFrame) {
    (
        dom.cframe_property(joint, "C0").unwrap_or(CFrame::IDENTITY),
        dom.cframe_property(joint, "C1").unwrap_or(CFrame::IDENTITY),
    )
}

fn joint_between(dom: &Dom, a: InstanceId, b: InstanceId) -> Option<InstanceId> {
    (dom.descendants(topmost(dom, a)).into_iter()).find(|&id| {
        if dom.is_destroyed(id) {
            return false;
        }
        let (Some(p0), Some(p1)) = (dom.ref_property(id, "Part0"), dom.ref_property(id, "Part1"))
        else {
            return false;
        };
        (p0 == a && p1 == b) || (p0 == b && p1 == a)
    })
}

fn arc(from: Vec3, to: Vec3) -> Quat {
    let (from, to) = (from.normalize_or_zero(), to.normalize_or_zero());
    if from.length_squared() <= 0.0 || to.length_squared() <= 0.0 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_arc(from, to)
}

fn turned_about(cf: CFrame, pivot: Vec3, turn: Quat) -> CFrame {
    let rotation = Mat3::from_quat(turn);
    CFrame {
        position: pivot + rotation * (cf.position - pivot),
        rotation: rotation * cf.rotation,
    }
}

fn two_bone(a: Vec3, b: Vec3, c: Vec3, target: Vec3, pole: Option<Vec3>) -> Option<(Vec3, Vec3)> {
    const EPSILON: f32 = 1e-5;
    let (first, second) = ((b - a).length(), (c - b).length());
    if !(first > EPSILON && second > EPSILON) {
        return None;
    }
    if !(a.is_finite() && b.is_finite() && c.is_finite() && target.is_finite()) {
        return None;
    }
    let to_target = target - a;
    let distance = to_target.length();
    let direction = if distance > EPSILON {
        to_target / distance
    } else {
        let fallback = (c - a).normalize_or_zero();
        if fallback.length_squared() > 0.0 {
            fallback
        } else {
            Vec3::Z
        }
    };
    let longest = first + second;
    let shortest = (first - second).abs();
    let reach = if distance > EPSILON {
        distance.clamp(shortest, longest)
    } else {
        shortest
    }
    .max(EPSILON);
    let cosine = ((first * first + reach * reach - second * second) / (2.0 * first * reach))
        .clamp(-1.0, 1.0);
    let sine = (1.0 - cosine * cosine).max(0.0).sqrt();
    let normal = bend_normal(a, b, c, direction, pole);
    let joint_at = a + direction * (first * cosine) + normal * (first * sine);
    let end_at = a + direction * reach;
    Some((joint_at, end_at))
}

fn bend_normal(a: Vec3, b: Vec3, c: Vec3, direction: Vec3, pole: Option<Vec3>) -> Vec3 {
    let flat = |v: Vec3| {
        let v = v - direction * v.dot(direction);
        (v.length_squared() > 1e-10).then(|| v.normalize())
    };
    pole.and_then(|p| flat(p - a))
        .or_else(|| flat(b - a))
        .or_else(|| flat(c - a))
        .unwrap_or_else(|| {
            let axis = if direction.x.abs() < 0.9 {
                Vec3::X
            } else {
                Vec3::Y
            };
            (axis - direction * axis.dot(direction)).normalize()
        })
}

#[cfg(test)]
mod solve_tests {
    use super::*;

    fn near(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn two_bone_reaches_a_reachable_target_with_both_lengths_kept() {
        let a = Vec3::ZERO;
        let b = Vec3::X;
        let c = Vec3::new(2.0, 0.0, 0.0);
        let target = Vec3::new(1.0, 1.0, 0.0);
        let (joint, end) = two_bone(a, b, c, target, None).unwrap();
        assert!(near(end, target), "{end:?}");
        assert!(((joint - a).length() - 1.0).abs() < 1e-4, "{joint:?}");
        assert!(((end - joint).length() - 1.0).abs() < 1e-4, "{joint:?}");
    }

    #[test]
    fn two_bone_stretches_toward_an_unreachable_target_and_stops_at_full_reach() {
        let a = Vec3::ZERO;
        let (joint, end) = two_bone(
            a,
            Vec3::X,
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 0.0),
            None,
        )
        .unwrap();
        assert!((end.length() - 2.0).abs() < 1e-4, "{end:?}");
        assert!(near(end.normalize(), Vec3::X));
        assert!((joint.length() - 1.0).abs() < 1e-4, "{joint:?}");
        assert!(((end - joint).length() - 1.0).abs() < 1e-4, "{joint:?}");
    }

    #[test]
    fn two_bone_folds_toward_a_target_inside_the_inner_circle() {
        let a = Vec3::ZERO;
        let (joint, end) = two_bone(a, Vec3::X, Vec3::new(2.0, 0.0, 0.0), a, None).unwrap();
        assert!(joint.is_finite() && end.is_finite(), "{joint:?} {end:?}");
        assert!((end.length() - 1e-5).abs() < 1e-4, "{end:?}");
        assert!(((end - joint).length() - 1.0).abs() < 1e-4, "{joint:?}");
    }

    #[test]
    fn two_bone_refuses_degenerate_geometry() {
        assert_eq!(
            two_bone(Vec3::ZERO, Vec3::ZERO, Vec3::X, Vec3::Y, None),
            None
        );
        assert_eq!(two_bone(Vec3::ZERO, Vec3::X, Vec3::X, Vec3::Y, None), None);
        assert_eq!(
            two_bone(
                Vec3::ZERO,
                Vec3::X,
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::NAN,
                None
            ),
            None
        );
    }

    #[test]
    fn the_pole_picks_the_bend_plane() {
        let a = Vec3::ZERO;
        let b = Vec3::X;
        let c = Vec3::new(2.0, 0.0, 0.0);
        let target = Vec3::X;
        let (up, _) = two_bone(a, b, c, target, Some(Vec3::new(0.0, 0.0, 5.0))).unwrap();
        let (down, _) = two_bone(a, b, c, target, Some(Vec3::new(0.0, 0.0, -5.0))).unwrap();
        assert!(up.z > 0.0, "{up:?}");
        assert!(down.z < 0.0, "{down:?}");
    }
}
