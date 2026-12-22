//! IKControl's chain and final-target queries
//! (docs/behavior/characters/ik-control.md).
//!
//! An IKControl names a ChainRoot and an EndEffector; the chain between them
//! is the joints of the rig that connect them, and the queries report those
//! joints. The final target is computed from the Target, Offset,
//! EndEffectorOffset and Weight properties at each animation step, and
//! SmoothTime eases it with the documented critically damped spring. The
//! animation step also solves enabled two-joint chains, writing their
//! Motor6D Transforms.

use glam::{Mat3, Quat, Vec3};
use mlua::Lua;
use rook_dom::{Dom, InstanceId};
use rook_physics::joints::held_frame;
use rook_types::CFrame;
use rustc_hash::FxHashMap;

use crate::animation::{Animations, same_assembly};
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
    let count = with_world(lua, |w| nodes(w, this).len().saturating_sub(1));
    Outcome::ret(lua, count as f64)
}

fn chain_length(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let length = with_world(lua, |w| {
        (nodes(w, this).windows(2))
            .map(|pair| pair[0].position.distance(pair[1].position))
            .fold(0.0, |sum, segment| sum + segment)
    });
    Outcome::ret(lua, f64::from(length))
}

fn node_world_cframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = a.number(0)? as i64;
    let found = with_world(lua, |w| node_at(&nodes(w, this), index));
    Outcome::ret(lua, LCFrame(found.unwrap_or(CFrame::IDENTITY)))
}

fn node_local_cframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = a.number(0)? as i64;
    let found = with_world(lua, |w| {
        let nodes = nodes(w, this);
        let node = node_at(&nodes, index)?;
        let parent = node_at(&nodes, index - 1).unwrap_or(CFrame::IDENTITY);
        Some(parent.inverse() * node)
    });
    Outcome::ret(lua, LCFrame(found.unwrap_or(CFrame::IDENTITY)))
}

fn node_at(nodes: &[CFrame], index: i64) -> Option<CFrame> {
    let index = usize::try_from(index.checked_sub(1)?).ok()?;
    nodes.get(index).copied()
}

fn raw_final_target(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let raw = with_world(lua, |w| w.animation.ik.get(&this).and_then(|c| c.target));
    Outcome::ret(
        lua,
        LCFrame(raw.map_or(CFrame::IDENTITY, |target| target.raw)),
    )
}

fn smoothed_final_target(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let raw = with_world(lua, |w| w.animation.ik.get(&this).and_then(|c| c.target));
    Outcome::ret(
        lua,
        LCFrame(raw.map_or(CFrame::IDENTITY, |target| target.smoothed)),
    )
}

#[derive(Debug, Default)]
pub(crate) struct Control {
    chain: Option<Chain>,
    target: Option<Target>,
}

#[derive(Debug, Clone, PartialEq)]
struct Chain {
    root: InstanceId,
    end: InstanceId,
    links: Links,
}

#[derive(Debug, Clone, PartialEq)]
enum Links {
    Ends,
    Joints {
        root_part: InstanceId,
        joints: Vec<InstanceId>,
    },
}

pub(crate) fn resolve_chain(w: &mut World, control: InstanceId) {
    let chain = live_chain(&w.dom, control);
    w.animation.ik.entry(control).or_default().chain = chain;
}

fn ends(dom: &Dom, control: InstanceId) -> Option<(InstanceId, InstanceId)> {
    if dom.is_destroyed(control) {
        return None;
    }
    Some((
        dom.ref_property(control, "ChainRoot")?,
        dom.ref_property(control, "EndEffector")?,
    ))
}

fn live_chain(dom: &Dom, control: InstanceId) -> Option<Chain> {
    let (root, end) = ends(dom, control)?;
    if dom.is_destroyed(root) || dom.is_destroyed(end) {
        return None;
    }
    let (root_part, end_part) = (anchor_part(dom, root)?, anchor_part(dom, end)?);
    let links = if root_part == end_part {
        Links::Ends
    } else {
        Links::Joints {
            root_part,
            joints: joint_path(dom, root_part, end_part)?,
        }
    };
    Some(Chain { root, end, links })
}

/// The world CFrames of `control`'s chain nodes, from the ChainRoot, or
/// empty when it doesn't resolve to a chain. Measured: a node is a joint,
/// posed from the root part through the joints, wherever the parts are.
fn nodes(w: &World, control: InstanceId) -> Vec<CFrame> {
    let dom = &w.dom;
    let Some((root, end)) = ends(dom, control) else {
        return Vec::new();
    };
    let chain = if dom.is_destroyed(root) || dom.is_destroyed(end) {
        (w.animation.ik.get(&control))
            .and_then(|kept| kept.chain.clone())
            .filter(|chain| chain.root == root && chain.end == end)
    } else {
        live_chain(dom, control)
    };
    match chain.map(|chain| chain.links) {
        None => Vec::new(),
        Some(Links::Ends) if root == end => vec![node_cframe(dom, root)],
        Some(Links::Ends) => vec![node_cframe(dom, root), node_cframe(dom, end)],
        Some(Links::Joints { root_part, joints }) => joint_nodes(dom, root_part, &joints),
    }
}

fn joint_nodes(dom: &Dom, root_part: InstanceId, joints: &[InstanceId]) -> Vec<CFrame> {
    let mut part = root_part;
    let mut at = part_cframe(dom, part);
    let mut nodes = Vec::with_capacity(joints.len());
    for &joint in joints {
        let Some(next) = other_part(dom, joint, part) else {
            break;
        };
        if dom.is_a(joint, "JointInstance") {
            let (near, far) = joint_frames(dom, joint, part);
            let motion = outward(dom, joint, part, held_frame(dom, joint, "Transform"));
            let pivot = at * near;
            nodes.push(pivot);
            at = pivot * motion * far.inverse();
        } else {
            nodes.push(at);
            at = at * part_cframe(dom, part).inverse() * part_cframe(dom, next);
        }
        part = next;
    }
    nodes
}

fn other_part(dom: &Dom, joint: InstanceId, part: InstanceId) -> Option<InstanceId> {
    let (p0, p1) = (
        dom.ref_property(joint, "Part0")?,
        dom.ref_property(joint, "Part1")?,
    );
    Some(if p0 == part { p1 } else { p0 })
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

/// The joints of the shortest path from `from` to `to`, in order, or None
/// when no joints connect them.
fn joint_path(dom: &Dom, from: InstanceId, to: InstanceId) -> Option<Vec<InstanceId>> {
    let mut links: FxHashMap<InstanceId, Vec<(InstanceId, InstanceId)>> = FxHashMap::default();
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
        links.entry(p0).or_default().push((p1, id));
        links.entry(p1).or_default().push((p0, id));
    }
    let mut reached: FxHashMap<InstanceId, (InstanceId, InstanceId)> = FxHashMap::default();
    let mut queue = std::collections::VecDeque::from([from]);
    while let Some(part) = queue.pop_front() {
        if part == to {
            let mut path = Vec::new();
            let mut at = to;
            while at != from {
                let (before, joint) = reached[&at];
                path.push(joint);
                at = before;
            }
            path.reverse();
            return Some(path);
        }
        for &(next, joint) in links.get(&part).into_iter().flatten() {
            if next != from
                && let std::collections::hash_map::Entry::Vacant(entry) = reached.entry(next)
            {
                entry.insert((part, joint));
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
        return part_cframe(dom, part) * held_frame(dom, id, "C1");
    }
    if let Some(part) = dom.ref_property(id, "Part0") {
        return part_cframe(dom, part) * held_frame(dom, id, "C0");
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
fn raw_target(dom: &Dom, control: InstanceId, limb: Option<&Limb>) -> CFrame {
    let Some(target) = dom
        .ref_property(control, "Target")
        .filter(|&t| !dom.is_destroyed(t))
    else {
        return CFrame::IDENTITY;
    };
    let offset = dom
        .cframe_property(control, "Offset")
        .unwrap_or(CFrame::IDENTITY);
    let effector_offset = dom
        .cframe_property(control, "EndEffectorOffset")
        .unwrap_or(CFrame::IDENTITY);
    let mut aim = node_cframe(dom, target) * offset * effector_offset;
    let weight = dom
        .number_property(control, "Weight")
        .unwrap_or(1.0)
        .clamp(0.0, 1.0) as f32;
    let effector = limb.map(|limb| limb.effector).or_else(|| {
        dom.ref_property(control, "EndEffector")
            .filter(|&e| !dom.is_destroyed(e))
            .map(|e| node_cframe(dom, e))
    });
    if dom.enum_property(control, "Type").unwrap_or(0) == LOOK_AT
        && let Some(effector) = effector
    {
        aim = CFrame {
            position: aim.position,
            rotation: CFrame::look_at(effector.position, aim.position, Vec3::Y).rotation,
        };
    }
    effector.map_or(aim, |effector| effector.lerp(aim, weight))
}

/// The CFrames a control's last animation step aimed at.
#[derive(Debug, Clone, Copy)]
struct Target {
    raw: CFrame,
    smoothed: CFrame,
    velocity: Vec3,
    angular: Vec3,
}

impl Target {
    fn at(raw: CFrame) -> Self {
        Self {
            raw,
            smoothed: raw,
            velocity: Vec3::ZERO,
            angular: Vec3::ZERO,
        }
    }

    /// Ease toward `raw` for `dt` seconds with a critically damped spring.
    /// A zero SmoothTime goes straight to it.
    fn ease(self, raw: CFrame, smooth_time: f64, dt: f64) -> Self {
        if smooth_time <= 0.0 {
            return Self::at(raw);
        }
        if dt <= 0.0 {
            return Self { raw, ..self };
        }
        let mut next = Self { raw, ..self };
        let omega = (2.0 / smooth_time) as f32;
        let dt = dt as f32;
        let decay = (-omega * dt).exp();
        let position = spring_axis(
            self.smoothed.position,
            raw.position,
            &mut next.velocity,
            omega,
            dt,
            decay,
        );
        let mut error = (Quat::from_mat3(&self.smoothed.rotation)
            * Quat::from_mat3(&raw.rotation).inverse())
        .normalize();
        if error.w < 0.0 {
            error = Quat::from_xyzw(-error.x, -error.y, -error.z, -error.w);
        }
        let (axis, angle) = error.to_axis_angle();
        let turned = spring_axis(
            axis * angle,
            Vec3::ZERO,
            &mut next.angular,
            omega,
            dt,
            decay,
        );
        let rotation = Quat::from_scaled_axis(turned) * Quat::from_mat3(&raw.rotation);
        next.smoothed = CFrame {
            position,
            rotation: Mat3::from_quat(rotation.normalize()),
        };
        next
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
/// AnimationController over the pose `animated` gives, highest Priority
/// last, and return the Motor6Ds to write with their new Transform.
pub(crate) fn solve(
    dom: &Dom,
    a: &mut Animations,
    animator: InstanceId,
    dt: f64,
    animated: impl FnOnce() -> FxHashMap<InstanceId, CFrame>,
) -> Vec<(InstanceId, CFrame)> {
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
    if controls.is_empty() {
        return Vec::new();
    }
    controls.sort_by_key(|&(priority, _)| priority);
    let mut transforms = animated();
    let mut writes = Vec::new();
    for (_, control) in controls {
        if !dom.bool_property(control, "Enabled").unwrap_or(true) {
            continue;
        }
        let limb = Limb::of(dom, control, &transforms);
        aim(dom, a, control, limb.as_ref(), dt);
        let solved = limb.map_or_else(Vec::new, |limb| solve_control(dom, control, &limb));
        transforms.extend(solved.iter().copied());
        writes.extend(solved);
    }
    writes
}

struct Limb {
    first: InstanceId,
    second: InstanceId,
    root_part: InstanceId,
    mid_part: InstanceId,
    root: CFrame,
    mid: CFrame,
    end: CFrame,
    effector: CFrame,
}

impl Limb {
    fn of(
        dom: &Dom,
        control: InstanceId,
        transforms: &FxHashMap<InstanceId, CFrame>,
    ) -> Option<Self> {
        let live = |name| {
            dom.ref_property(control, name)
                .filter(|&id| !dom.is_destroyed(id))
        };
        let (chain_root, effector) = (live("ChainRoot")?, live("EndEffector")?);
        let (root_part, end_part) = (anchor_part(dom, chain_root)?, anchor_part(dom, effector)?);
        let &[first, second] = joint_path(dom, root_part, end_part)?.as_slice() else {
            return None;
        };
        if !dom.is_a(first, "Motor6D") || !dom.is_a(second, "Motor6D") {
            return None;
        }
        let mid_part = other_part(dom, first, root_part)?;
        let held = |joint, near: InstanceId, at: CFrame, far: InstanceId| {
            if !same_assembly(dom, near, far) {
                return part_cframe(dom, far);
            }
            let transform = transforms
                .get(&joint)
                .copied()
                .unwrap_or_else(|| held_frame(dom, joint, "Transform"));
            let (near_frame, far_frame) = joint_frames(dom, joint, near);
            at * near_frame * outward(dom, joint, near, transform) * far_frame.inverse()
        };
        let root = part_cframe(dom, root_part);
        let mid = held(first, root_part, root, mid_part);
        let end = held(second, mid_part, mid, end_part);
        let on_end = part_cframe(dom, end_part).inverse() * node_cframe(dom, effector);
        Some(Self {
            first,
            second,
            root_part,
            mid_part,
            root,
            mid,
            end,
            effector: end * on_end,
        })
    }
}

fn aim(dom: &Dom, a: &mut Animations, control: InstanceId, limb: Option<&Limb>, dt: f64) {
    let raw = raw_target(dom, control, limb);
    let smooth_time = dom.number_property(control, "SmoothTime").unwrap_or(0.05);
    let kept = &mut a.ik.entry(control).or_default().target;
    *kept = Some(kept.map_or_else(|| Target::at(raw), |t| t.ease(raw, smooth_time, dt)));
}

fn solve_control(dom: &Dom, control: InstanceId, limb: &Limb) -> Vec<(InstanceId, CFrame)> {
    let weight = (dom.number_property(control, "Weight").unwrap_or(1.0)).clamp(0.0, 1.0) as f32;
    let Some(target) = dom
        .ref_property(control, "Target")
        .filter(|&t| !dom.is_destroyed(t))
    else {
        return Vec::new();
    };
    let &Limb {
        first,
        second,
        root_part,
        mid_part,
        root: root_cf,
        mid: mid_cf,
        end: end_cf,
        effector,
    } = limb;
    let offset = dom
        .cframe_property(control, "Offset")
        .unwrap_or(CFrame::IDENTITY);
    let effector_offset = dom
        .cframe_property(control, "EndEffectorOffset")
        .unwrap_or(CFrame::IDENTITY);
    let aim = node_cframe(dom, target) * offset * effector_offset;
    let goal = effector.lerp(aim, weight);
    let pole = dom
        .ref_property(control, "Pole")
        .filter(|&p| !dom.is_destroyed(p))
        .map(|p| node_cframe(dom, p).position);
    let kind = dom.enum_property(control, "Type").unwrap_or(0);
    let (near_first, far_first) = joint_frames(dom, first, root_part);
    let (near_second, far_second) = joint_frames(dom, second, mid_part);
    let pivot_first = root_cf * near_first;
    let pivot_second = mid_cf * near_second;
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
        let pivot_second_new = mid_new * near_second;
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
        let motion = (root_cf * near_first).inverse() * mid_new * far_first;
        writes.push((first, outward(dom, first, root_part, motion)));
    }
    let motion = (mid_new * near_second).inverse() * end_new * far_second;
    writes.push((second, outward(dom, second, mid_part, motion)));
    writes
        .into_iter()
        .filter(|(_, transform)| transform.position.is_finite() && transform.rotation.is_finite())
        .collect()
}

fn joint_frames(dom: &Dom, joint: InstanceId, near: InstanceId) -> (CFrame, CFrame) {
    let (c0, c1) = (held_frame(dom, joint, "C0"), held_frame(dom, joint, "C1"));
    if dom.ref_property(joint, "Part0") == Some(near) {
        (c0, c1)
    } else {
        (c1, c0)
    }
}

fn outward(dom: &Dom, joint: InstanceId, near: InstanceId, transform: CFrame) -> CFrame {
    if dom.ref_property(joint, "Part0") == Some(near) {
        transform
    } else {
        transform.inverse()
    }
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
    fn a_target_eases_its_rotation_from_the_old_one_to_the_new_one() {
        let turned = |angle: f32| CFrame {
            position: Vec3::ZERO,
            rotation: Mat3::from_rotation_y(angle),
        };
        let angle = |t: &Target| t.smoothed.rotation.x_axis.angle_between(Vec3::X);
        let mut target = Target::at(turned(0.0)).ease(turned(1.0), 0.5, 1.0 / 60.0);
        let first = angle(&target);
        assert!(first > 0.0 && first < 0.05, "{first}");
        let mut before = first;
        for _ in 0..240 {
            target = target.ease(turned(1.0), 0.5, 1.0 / 60.0);
            let now = angle(&target);
            assert!(now >= before - 1e-3 && now <= 1.001, "{before} then {now}");
            before = now;
        }
        assert!((before - 1.0).abs() < 1e-3, "{before}");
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
