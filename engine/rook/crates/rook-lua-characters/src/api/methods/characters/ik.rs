//! IKControl's chain and final-target queries
//! (docs/behavior/characters/ik-control.md).
//!
//! An IKControl names a ChainRoot and an EndEffector; the chain between them
//! is the joint that holds the ChainRoot and the joints of the rig that
//! connect them, and the queries report those joints. The final target is
//! computed from the Target, Offset, EndEffectorOffset and Weight properties
//! at each animation step, and SmoothTime eases it with the documented
//! critically damped spring. The animation step also solves enabled chains
//! of two or three joints, or for LookAt of any length, writing their Motor6D
//! Transforms.

mod straight;

use crate::characters_area::AT;
use glam::{Mat3, Quat, Vec3};
use mlua::Lua;
use rook_dom::{Dom, InstanceId};
use rook_physics::joints::{endpoints, frames, held_frame};
use rook_types::CFrame;
use rustc_hash::FxHashMap;

use crate::animation::{Animations, same_assembly};
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::world::World;
use crate::types::LCFrame;

const TRANSFORM: u32 = 0;
const POSITION: u32 = 1;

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
            .map(|pair| pair[0].at.position.distance(pair[1].at.position))
            .fold(0.0, |sum, segment| sum + segment)
    });
    Outcome::ret(lua, f64::from(length))
}

fn node_world_cframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = a.number(0)? as i64;
    let found = with_world(lua, |w| Some(nodes(w, this).get(slot(index)?)?.at));
    Outcome::ret(lua, LCFrame(found.unwrap_or(CFrame::IDENTITY)))
}

fn node_local_cframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = a.number(0)? as i64;
    let found = with_world(lua, |w| {
        let nodes = nodes(w, this);
        let node = nodes.get(slot(index)?)?;
        let before = slot(index - 1).and_then(|i| nodes.get(i));
        Some(before.map_or(CFrame::IDENTITY, |n| n.turned).inverse() * node.at)
    });
    Outcome::ret(lua, LCFrame(found.unwrap_or(CFrame::IDENTITY)))
}

fn slot(index: i64) -> Option<usize> {
    usize::try_from(index.checked_sub(1)?).ok()
}

fn raw_final_target(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let raw = with_world(lua, |w| {
        w.area[AT].animation.ik.get(&this).and_then(|c| c.target)
    });
    Outcome::ret(
        lua,
        LCFrame(raw.map_or(CFrame::IDENTITY, |target| target.raw)),
    )
}

fn smoothed_final_target(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let raw = with_world(lua, |w| {
        w.area[AT].animation.ik.get(&this).and_then(|c| c.target)
    });
    Outcome::ret(
        lua,
        LCFrame(raw.map_or(CFrame::IDENTITY, |target| target.smoothed)),
    )
}

#[derive(Debug, Default)]
pub(crate) struct Control {
    chain: Option<Chain>,
    target: Option<Target>,
    bound: Option<straight::Bound>,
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
        start: InstanceId,
        joints: Vec<InstanceId>,
    },
}

#[derive(Debug, Clone, Copy)]
struct Node {
    at: CFrame,
    turned: CFrame,
}

impl From<CFrame> for Node {
    fn from(at: CFrame) -> Self {
        Self { at, turned: at }
    }
}

pub(crate) fn animators(dom: &mut Dom, a: &mut Animations) -> Vec<InstanceId> {
    let Some(class) = rook_reflection::database().class_by_name("IKControl") else {
        return Vec::new();
    };
    dom.track_class(class.id);
    (dom.each_of(class.id))
        .filter(|&control| !dom.is_destroyed(control))
        .filter_map(|control| {
            let animator = animator_of(dom, control)
                .filter(|&animator| dom.ancestors(animator).any(|at| dom.is_a(at, "WorldRoot")));
            if animator.is_none()
                && let Some(kept) = a.ik.get_mut(&control)
            {
                kept.bound = None;
            }
            animator
        })
        .collect()
}

fn animator_of(dom: &Dom, control: InstanceId) -> Option<InstanceId> {
    let parent = dom.parent(control)?;
    let held = |holder| dom.find_first_child_of_class(holder, "Animator");
    held(parent).or_else(|| {
        std::iter::once(parent)
            .chain(dom.ancestors(parent))
            .take_while(|&at| !dom.is_a(at, "WorldRoot"))
            .find_map(|at| {
                (dom.children(at).iter().copied())
                    .filter(|&c| dom.is_a(c, "Humanoid") || dom.is_a(c, "AnimationController"))
                    .find_map(held)
            })
    })
}

pub(crate) fn resolve_chain(w: &mut World, control: InstanceId) {
    let chain = live_chain(&w.dom, control);
    let kept = w.area[AT].animation.ik.entry(control).or_default();
    kept.chain = chain;
    kept.bound = None;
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
        let (start, joints) = chain_joints(dom, root_part, end_part)?;
        Links::Joints { start, joints }
    };
    Some(Chain { root, end, links })
}

/// The world CFrames of `control`'s chain nodes, from the ChainRoot, or
/// empty when it doesn't resolve to a chain. Measured: a node is a joint,
/// posed from the root part through the joints, wherever the parts are.
fn nodes(w: &World, control: InstanceId) -> Vec<Node> {
    let dom = &w.dom;
    let Some((root, end)) = ends(dom, control) else {
        return Vec::new();
    };
    let chain = if dom.is_destroyed(root) || dom.is_destroyed(end) {
        (w.area[AT].animation.ik.get(&control))
            .and_then(|kept| kept.chain.clone())
            .filter(|chain| chain.root == root && chain.end == end)
    } else {
        live_chain(dom, control)
    };
    match chain.map(|chain| chain.links) {
        None => Vec::new(),
        Some(Links::Ends) if root == end => vec![node_cframe(dom, root).into()],
        Some(Links::Ends) => [root, end].map(|id| node_cframe(dom, id).into()).to_vec(),
        Some(Links::Joints { start, joints }) => joint_nodes(dom, start, &joints),
    }
}

fn joint_nodes(dom: &Dom, start: InstanceId, joints: &[InstanceId]) -> Vec<Node> {
    let mut part = start;
    let mut at = part_cframe(dom, part);
    let mut nodes = Vec::with_capacity(joints.len());
    for &joint in joints {
        let Some(next) = other_part(dom, joint, part) else {
            break;
        };
        let transform = held_frame(dom, joint, "Transform");
        let pivot = pivot(dom, joint, part, at);
        nodes.push(Node {
            at: pivot,
            turned: if frames_parts(dom, joint) {
                pivot * outward(dom, joint, part, transform)
            } else {
                pivot
            },
        });
        at = across(dom, joint, part, at, transform);
        part = next;
    }
    nodes
}

fn frames_parts(dom: &Dom, joint: InstanceId) -> bool {
    dom.is_a(joint, "JointInstance") || dom.is_a(joint, "AnimationConstraint")
}

fn pivot(dom: &Dom, joint: InstanceId, near: InstanceId, at: CFrame) -> CFrame {
    if frames_parts(dom, joint) {
        at * joint_frames(dom, joint, near).0
    } else {
        at
    }
}

fn across(dom: &Dom, joint: InstanceId, near: InstanceId, at: CFrame, transform: CFrame) -> CFrame {
    if frames_parts(dom, joint) {
        let (near_frame, far_frame) = joint_frames(dom, joint, near);
        return at * near_frame * outward(dom, joint, near, transform) * far_frame.inverse();
    }
    other_part(dom, joint, near).map_or(at, |far| {
        at * part_cframe(dom, near).inverse() * part_cframe(dom, far)
    })
}

fn other_part(dom: &Dom, joint: InstanceId, part: InstanceId) -> Option<InstanceId> {
    let [p0, p1] = endpoints(dom, joint);
    let (p0, p1) = (p0?, p1?);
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
    let [p0, p1] = endpoints(dom, id);
    p1.or(p0).filter(|&p| dom.is_a(p, "BasePart"))
}

fn chain_joints(
    dom: &Dom,
    root: InstanceId,
    end: InstanceId,
) -> Option<(InstanceId, Vec<InstanceId>)> {
    let mut joints = joint_path(dom, root, end)?;
    let top = topmost(dom, root);
    let attached = dom.children(root).iter().flat_map(|&at| dom.referrers(at));
    let holding = dom
        .referrers(root)
        .iter()
        .chain(attached)
        .find_map(|&(joint, _)| {
            let [Some(parent), Some(child)] = endpoints(dom, joint) else {
                return None;
            };
            (frames_parts(dom, joint)
                && !dom.is_destroyed(joint)
                && !joints.contains(&joint)
                && child == root
                && parent != root
                && dom.is_a(parent, "BasePart")
                && topmost(dom, joint) == top)
                .then_some((parent, joint))
        });
    Some(match holding {
        Some((parent, joint)) => {
            joints.insert(0, joint);
            (parent, joints)
        }
        None => (root, joints),
    })
}

/// The joints of the shortest path from `from` to `to`, in order, or None
/// when no joints connect them.
fn joint_path(dom: &Dom, from: InstanceId, to: InstanceId) -> Option<Vec<InstanceId>> {
    let mut links: FxHashMap<InstanceId, Vec<(InstanceId, InstanceId)>> = FxHashMap::default();
    for id in dom.descendants(topmost(dom, from)) {
        if dom.is_destroyed(id)
            || matches!(
                dom.class_name(id),
                "RigidConstraint" | "NoCollisionConstraint"
            )
        {
            continue;
        }
        let [Some(p0), Some(p1)] = endpoints(dom, id) else {
            continue;
        };
        if !dom.is_a(p0, "BasePart") || !dom.is_a(p1, "BasePart") {
            continue;
        }
        links.entry(p0).or_default().push((p1, id));
        links.entry(p1).or_default().push((p0, id));
    }
    for ways in links.values_mut() {
        ways.sort_by_key(|&(_, joint)| !posable(dom, joint));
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
    let [p0, p1] = endpoints(dom, id);
    if let Some(part) = p1 {
        return part_cframe(dom, part) * frames(dom, id)[1];
    }
    if let Some(part) = p0 {
        return part_cframe(dom, part) * frames(dom, id)[0];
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

#[derive(Debug, Clone, Copy)]
struct Goal {
    raw: CFrame,
    effector: CFrame,
}

fn goal(dom: &Dom, control: InstanceId, limb: Option<&Limb>, weight: f32) -> Option<Goal> {
    let target = dom
        .ref_property(control, "Target")
        .filter(|&t| !dom.is_destroyed(t))
        .map(|t| node_cframe(dom, t))?;
    let frame = |name| {
        dom.cframe_property(control, name)
            .unwrap_or(CFrame::IDENTITY)
    };
    let mut aim = target * frame("Offset");
    let live = || {
        dom.ref_property(control, "EndEffector")
            .filter(|&e| !dom.is_destroyed(e))
            .map(|e| node_cframe(dom, e))
    };
    let (effector, wrist, to_wrist) = match limb {
        Some(limb) => (
            limb.base * limb.effector,
            limb.base * limb.wrist,
            limb.effector.inverse() * limb.wrist,
        ),
        None => {
            let effector = live().unwrap_or(aim);
            (effector, effector, CFrame::IDENTITY)
        }
    };
    let kind = dom.enum_property(control, "Type").unwrap_or(TRANSFORM);
    if kind == LOOK_AT {
        aim.rotation = effector.rotation;
        let raw = wrist.lerp(aim, weight);
        return Some(Goal { raw, effector: raw });
    }
    if kind == POSITION {
        aim.rotation = effector.rotation;
    }
    let mut held = aim * frame("EndEffectorOffset").inverse();
    if kind == ROTATION {
        held.position = effector.position;
    }
    let effector = effector.lerp(held, weight);
    Some(Goal {
        raw: effector * to_wrist,
        effector,
    })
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
    fn at(raw: CFrame, smoothed: CFrame) -> Self {
        Self {
            raw,
            smoothed,
            velocity: Vec3::ZERO,
            angular: Vec3::ZERO,
        }
    }

    /// Ease toward the end effector's goal for `dt` seconds with a
    /// critically damped spring. A zero SmoothTime goes straight to the raw
    /// target.
    fn ease(self, Goal { raw, effector }: Goal, smooth_time: f64, dt: f64) -> Self {
        if smooth_time <= 0.0 {
            return Self::at(raw, raw);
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
            effector.position,
            &mut next.velocity,
            omega,
            dt,
            decay,
        );
        let mut error = (Quat::from_mat3(&self.smoothed.rotation)
            * Quat::from_mat3(&effector.rotation).inverse())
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
        let rotation = Quat::from_scaled_axis(turned) * Quat::from_mat3(&effector.rotation);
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

/// Solve the IKControls under `animator`'s Humanoid or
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
    let rig = dom
        .parent(holder)
        .filter(|&model| !dom.is_a(model, "WorldRoot"));
    let under = match rig {
        Some(model) => dom.descendants(model),
        None => dom.children(holder).to_vec(),
    };
    let mut controls: Vec<(i64, InstanceId)> = (under.into_iter())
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
    let animated = animated();
    let mut transforms = animated.clone();
    let mut writes = Vec::new();
    for (_, control) in controls {
        let enabled = dom.bool_property(control, "Enabled").unwrap_or(true);
        let weight = if enabled {
            (dom.number_property(control, "Weight").unwrap_or(1.0)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let limb = Limb::of(dom, control, &transforms);
        let goal = goal(dom, control, limb.as_ref(), weight);
        aim(dom, a, control, goal, dt);
        let mut bound = a.ik.entry(control).or_default().bound.take();
        let (true, Some(limb), Some(goal)) = (enabled, limb, goal) else {
            continue;
        };
        let poses = Poses {
            animated: &animated,
            current: &transforms,
        };
        let solved = solve_control(dom, control, &limb, &poses, goal, weight, &mut bound);
        a.ik.entry(control).or_default().bound = bound;
        transforms.extend(solved.iter().copied());
        writes.extend(solved);
    }
    writes
}

#[derive(Clone)]
struct Limb {
    base: CFrame,
    joints: Vec<InstanceId>,
    parts: Vec<InstanceId>,
    held: Vec<CFrame>,
    effector: CFrame,
    wrist: CFrame,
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
        let kind = dom.enum_property(control, "Type").unwrap_or(TRANSFORM);
        if root_part == end_part && kind != LOOK_AT {
            return None;
        }
        let (start, joints) = chain_joints(dom, root_part, end_part)?;
        let mut parts = vec![start];
        let base = part_cframe(dom, start);
        let mut held = vec![CFrame::IDENTITY];
        for &joint in &joints {
            let (near, at) = (*parts.last()?, *held.last()?);
            let far = other_part(dom, joint, near)?;
            held.push(if same_assembly(dom, near, far) {
                let transform = transforms
                    .get(&joint)
                    .copied()
                    .unwrap_or_else(|| held_frame(dom, joint, "Transform"));
                across(dom, joint, near, at, transform)
            } else {
                base.inverse() * part_cframe(dom, far)
            });
            parts.push(far);
        }
        let end = *held.last()?;
        let on_end = part_cframe(dom, end_part).inverse() * node_cframe(dom, effector);
        let wrist = end * far_frame(dom, *joints.last()?, end_part);
        Some(Self {
            base,
            joints,
            parts,
            held,
            effector: end * on_end,
            wrist,
        })
    }

    fn placed(&self) -> Self {
        let mut placed = self.clone();
        for held in &mut placed.held {
            *held = self.base * *held;
        }
        placed.wrist = self.base * self.wrist;
        placed.effector = self.base * self.effector;
        placed.base = CFrame::IDENTITY;
        placed
    }

    fn turns_about(&self, dom: &Dom, joint: usize) -> Vec3 {
        let (id, near) = (self.joints[joint], self.parts[joint]);
        if !frames_parts(dom, id) {
            return self.held[joint].position;
        }
        (self.held[joint + 1] * joint_frames(dom, id, near).1).position
    }

    fn turn(&mut self, dom: &Dom, joint: usize, turn: Quat) {
        let at = self.turns_about(dom, joint);
        for held in &mut self.held[joint + 1..] {
            *held = turned_about(*held, at, turn);
        }
        self.wrist = turned_about(self.wrist, at, turn);
        self.effector = turned_about(self.effector, at, turn);
    }

    fn turn_wrist(&mut self, rotation: Mat3) {
        self.place_wrist(CFrame {
            position: self.wrist.position,
            rotation,
        });
    }

    fn place_wrist(&mut self, at: CFrame) {
        let moved = at * self.wrist.inverse();
        if let Some(end) = self.held.last_mut() {
            *end = moved * *end;
        }
        self.effector = moved * self.effector;
        self.wrist = at;
    }
}

fn far_frame(dom: &Dom, joint: InstanceId, far: InstanceId) -> CFrame {
    if frames_parts(dom, joint) {
        joint_frames(dom, joint, far).0
    } else {
        CFrame::IDENTITY
    }
}

fn aim(dom: &Dom, a: &mut Animations, control: InstanceId, goal: Option<Goal>, dt: f64) {
    let goal = goal.unwrap_or(Goal {
        raw: CFrame::IDENTITY,
        effector: CFrame::IDENTITY,
    });
    let smooth_time = dom.number_property(control, "SmoothTime").unwrap_or(0.05);
    let kept = &mut a.ik.entry(control).or_default().target;
    *kept = Some(match *kept {
        Some(target) => target.ease(goal, smooth_time, dt),
        None if smooth_time <= 0.0 => Target::at(goal.raw, goal.raw),
        None => Target::at(goal.raw, goal.effector),
    });
}

struct Poses<'a> {
    animated: &'a FxHashMap<InstanceId, CFrame>,
    current: &'a FxHashMap<InstanceId, CFrame>,
}

fn unposed_translations(
    dom: &Dom,
    joints: &[InstanceId],
    poses: &Poses,
) -> FxHashMap<InstanceId, CFrame> {
    let mut transforms = poses.current.clone();
    for &joint in joints {
        let current = poses
            .current
            .get(&joint)
            .copied()
            .unwrap_or_else(|| held_frame(dom, joint, "Transform"));
        let position = poses
            .animated
            .get(&joint)
            .map_or(Vec3::ZERO, |t| t.position);
        transforms.insert(
            joint,
            CFrame {
                position,
                rotation: current.rotation,
            },
        );
    }
    transforms
}

fn solve_control(
    dom: &Dom,
    control: InstanceId,
    limb: &Limb,
    poses: &Poses,
    goal: Goal,
    weight: f32,
    bound: &mut Option<straight::Bound>,
) -> Vec<(InstanceId, CFrame)> {
    let count = limb.joints.len();
    let kind = dom.enum_property(control, "Type").unwrap_or(TRANSFORM);
    let solves = match kind {
        LOOK_AT => count >= 1,
        _ => (1..=3).contains(&count),
    };
    if !solves || !limb.joints.iter().all(|&j| posable(dom, j)) {
        return Vec::new();
    }
    let effector = (limb.base.inverse() * goal.effector).position;
    let solved = match straight::solve(dom, control, limb, poses, effector, weight, bound) {
        Some(folded) => folded,
        None => {
            let Some(bent) = bend(dom, control, limb, poses, goal.raw, weight) else {
                return Vec::new();
            };
            bent
        }
    };
    let transform = |of: &Limb, i: usize| {
        let (joint, near) = (of.joints[i], of.parts[i]);
        let motion = pivot(dom, joint, near, of.held[i]).inverse()
            * of.held[i + 1]
            * joint_frames(dom, joint, near).1;
        let mut transform = outward(dom, joint, near, motion);
        if kind == POSITION && i + 1 == count {
            transform.rotation =
                (poses.animated.get(&joint)).map_or(Mat3::IDENTITY, |animated| animated.rotation);
        }
        transform
    };
    (0..count)
        .map(|i| (limb.joints[i], transform(&solved, i)))
        .filter(|(_, transform)| transform.position.is_finite() && transform.rotation.is_finite())
        .map(|(joint, transform)| (joint, orthonormal(transform)))
        .collect()
}

fn bend(
    dom: &Dom,
    control: InstanceId,
    limb: &Limb,
    poses: &Poses,
    goal: CFrame,
    weight: f32,
) -> Option<Limb> {
    let count = limb.joints.len();
    let kind = dom.enum_property(control, "Type").unwrap_or(TRANSFORM);
    let mut solved = limb.clone();
    if count > 1 && kind != LOOK_AT {
        let start = unposed_translations(dom, &limb.joints[1..], poses);
        solved = Limb::of(dom, control, &start)?;
    }
    let wanted = goal.position;
    let mut goal = limb.base.inverse() * goal;
    let whole = count == 1 && kind != LOOK_AT;
    if whole {
        if too_small_a_step((limb.base * solved.wrist).position, wanted) {
            goal.position = solved.wrist.position;
        }
        solved.place_wrist(goal);
    } else if kind != LOOK_AT {
        let passing = runs_passes(dom, control, &solved, poses, weight).then(|| {
            let (from, count) = if kind == ROTATION {
                (limb, 1)
            } else {
                (&solved, 10)
            };
            ([from.turns_about(dom, 1), from.wrist.position], count)
        });
        if !reach(dom, control, &mut solved, goal.position, passing) {
            return None;
        }
    }
    match kind {
        TRANSFORM | ROTATION if !whole => solved.turn_wrist(goal.rotation),
        LOOK_AT => {
            let target = dom
                .ref_property(control, "Target")
                .map(|t| node_cframe(dom, t))?;
            solved = limb.placed();
            look(dom, &mut solved, target.position, weight);
        }
        _ => {}
    }
    Some(solved)
}

fn too_small_a_step(from: Vec3, to: Vec3) -> bool {
    (to - from)
        .abs()
        .cmple(1e-5 * (from.abs() + Vec3::ONE))
        .all()
}

fn orthonormal(cf: CFrame) -> CFrame {
    CFrame {
        position: cf.position,
        rotation: Mat3::from_quat(Quat::from_mat3(&cf.rotation).normalize()),
    }
}

fn runs_passes(dom: &Dom, control: InstanceId, limb: &Limb, poses: &Poses, weight: f32) -> bool {
    let unset = |name| {
        dom.cframe_property(control, name)
            .is_none_or(|offset| offset == CFrame::IDENTITY)
    };
    let kind = dom.enum_property(control, "Type").unwrap_or(TRANSFORM);
    let measured = match kind {
        POSITION => weight >= 1.0,
        TRANSFORM => weight > 0.0,
        ROTATION => true,
        _ => false,
    };
    if !measured
        || limb.joints.len() != 3
        || !unset("Offset")
        || !unset("EndEffectorOffset")
        || dom
            .ref_property(control, "Pole")
            .is_some_and(|p| !dom.is_destroyed(p))
    {
        return false;
    }
    let unmoved = (limb.joints.iter().enumerate()).all(|(i, joint)| {
        poses.animated.get(joint).is_none_or(|posed| {
            posed.position == Vec3::ZERO && (i < 2 || posed.rotation == Mat3::IDENTITY)
        })
    });
    if !unmoved {
        return false;
    }
    if kind != POSITION {
        let mut transforms = poses.current.clone();
        if let Some(&last) = limb.joints.last() {
            transforms.insert(last, CFrame::IDENTITY);
        }
        return Limb::of(dom, control, &transforms).is_some_and(|rest| ends_straight(dom, &rest));
    }
    ends_straight(dom, limb)
}

fn ends_straight(dom: &Dom, limb: &Limb) -> bool {
    let second = limb.wrist.position - limb.turns_about(dom, 1);
    let last = limb.effector.position - limb.wrist.position;
    last.dot(second) > 0.0 && last.cross(second).length() <= 1e-4 * second.length()
}

fn passes(
    root: Vec3,
    [middle, end]: [Vec3; 2],
    [from_middle, from_end]: [Vec3; 2],
    goal: Vec3,
    count: usize,
) -> Option<(Vec3, Quat)> {
    let (first, second) = ((middle - root).length(), (end - middle).length());
    let line = (goal - root).try_normalize()?;
    let off = |at: Vec3| (at - root).cross(line).length();
    if off(from_middle) <= 1e-4 && off(from_end) <= 1e-4 {
        return None;
    }
    let mut joint_at = from_middle;
    let (mut along, mut second_turn) = (end - middle, Quat::IDENTITY);
    let hinge = [from_middle - root, goal - root]
        .into_iter()
        .map(|arm| arm.cross(from_end - from_middle))
        .find_map(Vec3::try_normalize)?;
    let mut follow = |next: Vec3| {
        second_turn = (swing(along, next, hinge) * second_turn).normalize();
        along = next;
    };
    for _ in 0..count {
        let back = goal + (joint_at - goal).try_normalize()? * second;
        follow(goal - back);
        joint_at = root + (back - root).try_normalize()? * first;
        follow((goal - joint_at).try_normalize()? * second);
    }
    Some((joint_at, second_turn))
}

fn reach(
    dom: &Dom,
    control: InstanceId,
    limb: &mut Limb,
    goal: Vec3,
    passing: Option<([Vec3; 2], usize)>,
) -> bool {
    let at = |limb: &Limb, i: usize| limb.turns_about(dom, i);
    let root = at(limb, 0);
    if limb.joints.len() == 2 {
        let arm = limb.wrist.position - root;
        if !(arm.length() > EPSILON && goal.is_finite()) {
            return false;
        }
        limb.turn(dom, 0, arc(arm, goal - root));
        return true;
    }
    let pole = dom
        .ref_property(control, "Pole")
        .filter(|&p| !dom.is_destroyed(p))
        .map(|p| (limb.base.inverse() * node_cframe(dom, p)).position);
    let middle = at(limb, 1);
    let end = limb.wrist.position;
    let passed = passing.and_then(|(from, count)| passes(root, [middle, end], from, goal, count));
    if let Some((joint_at, second_turn)) = passed {
        let first_turn = slight_arc(middle - root, joint_at - root);
        limb.turn(dom, 0, first_turn);
        limb.turn(dom, 1, second_turn * first_turn.inverse());
        return true;
    }
    let Some((joint_at, end_at)) = two_bone(root, middle, end, goal, pole) else {
        return false;
    };
    limb.turn(dom, 0, arc(middle - root, joint_at - root));
    let middle = at(limb, 1);
    limb.turn(dom, 1, arc(limb.wrist.position - middle, end_at - middle));
    true
}

fn look(dom: &Dom, limb: &mut Limb, target: Vec3, weight: f32) {
    const PASSES: usize = 8;
    const NEAR_ENOUGH: f32 = 0.1;
    let aim = |limb: &Limb, at: Vec3| {
        let look = limb.effector.look_vector().0;
        let to = at - limb.effector.position;
        let cross = look.cross(to);
        let angle = cross.length().atan2(look.dot(to));
        let axis = if angle > std::f32::consts::PI - 1e-3 {
            limb.effector.up_vector().0
        } else {
            cross.normalize_or_zero()
        };
        axis * angle
    };
    let from = limb.effector.position;
    let part_way = Quat::from_scaled_axis(aim(limb, target) * weight);
    let target = from + part_way * limb.effector.look_vector().0 * from.distance(target);
    let count = limb.joints.len();
    for pass in 0..PASSES {
        if pass > 0 && aim(limb, target).length() <= NEAR_ENOUGH.to_radians() {
            break;
        }
        for i in 0..count {
            let share = (i + 1) as f32 / count as f32;
            limb.turn(dom, i, Quat::from_scaled_axis(aim(limb, target) * share));
        }
    }
}

fn posable(dom: &Dom, joint: InstanceId) -> bool {
    dom.is_a(joint, "Motor6D") || dom.is_a(joint, "AnimationConstraint")
}

fn joint_frames(dom: &Dom, joint: InstanceId, near: InstanceId) -> (CFrame, CFrame) {
    let [c0, c1] = frames(dom, joint);
    if endpoints(dom, joint)[0] == Some(near) {
        (c0, c1)
    } else {
        (c1, c0)
    }
}

fn outward(dom: &Dom, joint: InstanceId, near: InstanceId, transform: CFrame) -> CFrame {
    if endpoints(dom, joint)[0] == Some(near) {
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

fn slight_arc(from: Vec3, to: Vec3) -> Quat {
    let (from, to) = (from.normalize_or_zero(), to.normalize_or_zero());
    let across = from.cross(to);
    across.try_normalize().map_or_else(
        || arc(from, to),
        |axis| Quat::from_axis_angle(axis, across.length().atan2(from.dot(to))),
    )
}

fn swing(from: Vec3, to: Vec3, hinge: Vec3) -> Quat {
    let (ahead, behind) = (from.normalize_or_zero(), to.normalize_or_zero());
    let reversed = ahead.dot(behind) < 0.0 && ahead.cross(behind).length() <= 1e-3;
    let about = (hinge - ahead * hinge.dot(ahead)).try_normalize();
    match about {
        Some(about) if reversed => Quat::from_axis_angle(about, std::f32::consts::PI),
        _ => slight_arc(from, to),
    }
}

fn turned_about(cf: CFrame, pivot: Vec3, turn: Quat) -> CFrame {
    let rotation = Mat3::from_quat(turn);
    CFrame {
        position: pivot + rotation * (cf.position - pivot),
        rotation: rotation * cf.rotation,
    }
}

const EPSILON: f32 = 1e-5;

fn two_bone(a: Vec3, b: Vec3, c: Vec3, target: Vec3, pole: Option<Vec3>) -> Option<(Vec3, Vec3)> {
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

    #[test]
    fn a_step_under_a_hundred_thousandth_of_the_place_is_not_taken() {
        for (at, step, taken) in [
            (Vec3::new(42160.6, 900.0, 0.0), Vec3::X * 0.4, false),
            (Vec3::new(42160.6, 900.0, 0.0), Vec3::X * 0.44, true),
            (Vec3::new(1.0, 901.98, 0.0), Vec3::Y * 0.0078, false),
            (Vec3::new(1.0, 901.98, 0.0), Vec3::Y * 0.0156, true),
            (Vec3::new(42160.6, 900.0, 0.0), Vec3::splat(0.25), true),
        ] {
            assert_eq!(!too_small_a_step(at, at + step), taken, "{at} by {step}");
        }
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn a_target_eases_its_rotation_from_the_old_one_to_the_new_one() {
        let turned = |angle: f32| CFrame {
            position: Vec3::ZERO,
            rotation: Mat3::from_rotation_y(angle),
        };
        let goal = Goal {
            raw: turned(1.0),
            effector: turned(1.0),
        };
        let angle = |t: &Target| t.smoothed.rotation.x_axis.angle_between(Vec3::X);
        let mut target = Target::at(turned(0.0), turned(0.0)).ease(goal, 0.5, 1.0 / 60.0);
        let first = angle(&target);
        assert!(first > 0.0 && first < 0.05, "{first}");
        let mut before = first;
        for _ in 0..240 {
            target = target.ease(goal, 0.5, 1.0 / 60.0);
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
