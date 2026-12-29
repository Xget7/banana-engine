//! Joints between parts, read straight from the DOM.
//!
//! Everything here works on the DOM alone, without the Rapier world, so
//! scripts can query and move assemblies synchronously (Rook's Luau API
//! calls it), and [`crate::Physics`] builds its bodies from the same rules.
//!
//! Facts below were observed in Studio 0.741 unless marked otherwise.

pub(crate) mod aims;
pub(crate) mod attached;
mod conditioning;
pub(crate) mod constraints;
pub(crate) mod drives;
pub(crate) mod movers;
mod pivots;
pub(crate) mod power;
pub(crate) mod readings;
mod snapping;
pub(crate) mod soft;
pub mod surfaces;
pub(crate) mod vehicle;

use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{CFrame, Value};
use rustc_hash::FxHashSet;

use crate::shape::is_part;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JointKind {
    /// `Part0 * C0 = Part1 * C1`: Weld, ManualWeld, Snap, Glue, ManualGlue.
    Fixed,
    /// `Part0 * C0 * Rz(CurrentAngle) = Part1 * C1`. CurrentAngle moves
    /// toward DesiredAngle by MaxVelocity radians per 60 Hz frame.
    Motor,
    /// A Motor with `Transform` applied before the angle.
    Motor6D,
    /// Keeps the parts' relative pose from when it became active.
    WeldConstraint,
    /// Rotate, RotateP and RotateV: rotation about C0's Z axis (the
    /// surface normal for joints MakeJoints creates). Rotate turns freely;
    /// RotateV and RotateP are driven ([`hinge_drive`]).
    Hinge,
    Rigid,
    Animation,
    Soft,
}

impl JointKind {
    pub fn of(class: &str) -> Option<Self> {
        Some(match class {
            "Weld" | "ManualWeld" | "Snap" | "Glue" | "ManualGlue" => Self::Fixed,
            "Motor" => Self::Motor,
            "Motor6D" => Self::Motor6D,
            "WeldConstraint" => Self::WeldConstraint,
            "Rotate" | "RotateP" | "RotateV" => Self::Hinge,
            "RigidConstraint" => Self::Rigid,
            "AnimationConstraint" => Self::Animation,
            _ => return None,
        })
    }

    /// Whether the joint makes its parts one assembly.
    pub fn is_rigid(self) -> bool {
        !matches!(self, Self::Hinge | Self::Soft)
    }

    pub(crate) fn holds_attachments(self) -> bool {
        matches!(self, Self::Rigid | Self::Animation | Self::Soft)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Joint {
    pub id: InstanceId,
    pub kind: JointKind,
    pub part0: InstanceId,
    pub part1: InstanceId,
}

impl Joint {
    pub fn other(&self, part: InstanceId) -> InstanceId {
        if part == self.part0 {
            self.part1
        } else {
            self.part0
        }
    }
}

/// A class Rook treats as a joint, active or not.
pub fn is_joint(dom: &Dom, id: InstanceId) -> bool {
    JointKind::of(dom.class_name(id)).is_some()
}

/// `Part0` and `Part1`, whether or not the joint is active.
pub fn endpoints(dom: &Dom, id: InstanceId) -> [Option<InstanceId>; 2] {
    if JointKind::of(dom.class_name(id)).is_some_and(JointKind::holds_attachments) {
        return held_by(dom, id).map(|held| held.map(|(part, _)| part));
    }
    [dom.ref_property(id, "Part0"), dom.ref_property(id, "Part1")]
}

pub(crate) fn is_attachment(class: &str) -> bool {
    matches!(class, "Attachment" | "Bone")
}

pub(crate) fn held_by(dom: &Dom, rigid: InstanceId) -> [Option<(InstanceId, CFrame)>; 2] {
    ["Attachment0", "Attachment1"].map(|end| {
        let mut at = dom.ref_property(rigid, end)?;
        let mut frame = CFrame::IDENTITY;
        while is_attachment(dom.class_name(at)) {
            if dom.class_name(at) == "Bone" {
                frame = held_frame(dom, at, "Transform") * frame;
            }
            frame = held_frame(dom, at, "CFrame") * frame;
            at = dom.parent(at)?;
        }
        is_part(dom, at).then_some((at, frame))
    })
}

pub fn frames(dom: &Dom, id: InstanceId) -> [CFrame; 2] {
    if JointKind::of(dom.class_name(id)).is_some_and(JointKind::holds_attachments) {
        return held_by(dom, id).map(|held| held.map_or(CFrame::IDENTITY, |(_, f)| f));
    }
    ["C0", "C1"].map(|name| held_frame(dom, id, name))
}

pub(crate) fn rigid_holders(dom: &Dom, attachment: InstanceId) -> Vec<InstanceId> {
    let mut out = Vec::new();
    let mut todo = vec![attachment];
    while let Some(at) = todo.pop() {
        for &(holder, _) in dom.referrers(at) {
            let kind = JointKind::of(dom.class_name(holder));
            if kind.is_some_and(JointKind::holds_attachments) && !out.contains(&holder) {
                out.push(holder);
            }
        }
        let below = dom.children(at).iter().copied();
        todo.extend(below.filter(|&c| is_attachment(dom.class_name(c))));
    }
    out
}

/// The joint `id` if it's active: enabled, joining two different parts
/// that are in one world under Workspace, and itself in it. JointInstances in
/// JointsService are active too; WeldConstraints there aren't.
pub fn active_joint(dom: &Dom, id: InstanceId) -> Option<Joint> {
    let kind = JointKind::of(dom.class_name(id))?;
    if dom.is_destroyed(id)
        || dom.bool_property(id, "Enabled") == Some(false)
        || (kind == JointKind::Animation && is_limp(dom, id))
    {
        return None;
    }
    let [Some(part0), Some(part1)] = endpoints(dom, id) else {
        return None;
    };
    let world = crate::shape::world_of(dom, part0)?;
    if part0 == part1
        || crate::shape::world_of(dom, part1) != Some(world)
        || !is_part(dom, part0)
        || !is_part(dom, part1)
    {
        return None;
    }
    let placed = crate::shape::world_of(dom, id) == Some(world)
        || (!(kind == JointKind::WeldConstraint || kind.holds_attachments())
            && dom
                .find_service("JointsService")
                .is_some_and(|js| dom.is_ancestor_of(js, id)));
    let soft = kind == JointKind::Animation && dom.bool_property(id, "IsKinematic") != Some(true);
    placed.then_some(Joint {
        id,
        kind: if soft { JointKind::Soft } else { kind },
        part0,
        part1,
    })
}

fn is_limp(dom: &Dom, joint: InstanceId) -> bool {
    dom.bool_property(joint, "IsKinematic") != Some(true)
        && ["MaxForce", "MaxTorque"]
            .into_iter()
            .all(|limit| dom.float_property(joint, limit) == Some(0.0))
}

pub fn reported_active(dom: &Dom, id: InstanceId) -> Option<bool> {
    match dom.class_name(id) {
        "AnimationConstraint" => Some(active_joint(dom, id).is_some()),
        "WeldConstraint" => Some(active_joint(dom, id).is_some_and(|weld| {
            let pair = [weld.part0, weld.part1];
            let newest = part_joints(dom, weld.part0).into_iter().rfind(|other| {
                other.kind == JointKind::WeldConstraint
                    && (pair == [other.part0, other.part1] || pair == [other.part1, other.part0])
            });
            let held = pair
                .iter()
                .all(|&part| dom.bool_property(part, "Anchored") == Some(true));
            !held && newest.is_some_and(|newest| newest.id == id)
        })),
        "RigidConstraint" => {
            let held = endpoints(dom, id)
                .into_iter()
                .all(|p| p.is_some_and(|p| dom.bool_property(p, "Anchored") == Some(true)));
            held.then_some(false)
        }
        _ => None,
    }
}

pub fn idle_torsion_angle(dom: &Dom, id: InstanceId) -> Option<f32> {
    if dom.class_name(id) != "TorsionSpringConstraint"
        || dom.bool_property(id, "Enabled") != Some(false)
    {
        return None;
    }
    let up = |name| {
        let (part, offset) = constraints::attachment(dom, dom.ref_property(id, name)?)?;
        Some((dom.cframe_property(part, "CFrame")? * offset).rotation * glam::Vec3::Y)
    };
    Some(
        up("Attachment0")?
            .angle_between(up("Attachment1")?)
            .to_degrees(),
    )
}

/// Active joints attached to `part`, in the order they were attached,
/// then those holding one of its attachments.
pub fn part_joints(dom: &Dom, part: InstanceId) -> Vec<Joint> {
    let mut seen = FxHashSet::default();
    let mut out: Vec<Joint> = dom
        .referrers(part)
        .iter()
        .filter(|(holder, _)| seen.insert(*holder))
        .filter_map(|&(holder, _)| active_joint(dom, holder))
        .collect();
    for &at in dom.children(part) {
        if !is_attachment(dom.class_name(at)) {
            continue;
        }
        for holder in rigid_holders(dom, at) {
            if out.iter().all(|j| j.id != holder) {
                out.extend(active_joint(dom, holder));
            }
        }
    }
    out
}

pub fn breakable_joints(dom: &Dom, part: InstanceId) -> Vec<Joint> {
    let mut out = part_joints(dom, part);
    out.retain(|j| j.kind != JointKind::Rigid);
    out
}

pub fn held_frame(dom: &Dom, joint: InstanceId, name: &str) -> CFrame {
    let frame = dom
        .cframe_property(joint, name)
        .unwrap_or(CFrame::IDENTITY)
        .or_unturned();
    if frame.position.is_finite() {
        frame
    } else {
        CFrame {
            position: glam::Vec3::ZERO,
            ..frame
        }
    }
}

/// What sits between `C0` and `C1`: `Part0 * C0 * middle = Part1 * C1`.
fn middle(dom: &Dom, j: &Joint) -> CFrame {
    let angle = || {
        CFrame::angles(
            0.0,
            0.0,
            dom.float_property(j.id, "CurrentAngle").unwrap_or(0.0),
        )
    };
    match j.kind {
        JointKind::Motor => angle(),
        JointKind::Motor6D => posed_frame(dom, j.id) * angle(),
        _ => CFrame::IDENTITY,
    }
}

/// Part1's pose relative to Part0 as the joint holds it.
pub fn offset(dom: &Dom, j: &Joint) -> CFrame {
    if j.kind == JointKind::WeldConstraint {
        // What [`capture_weld`] kept, which files and replication carry.
        // Files from before Roblox kept it hold the parts where it is.
        return match dom.property_id(j.id, "CFrame0") {
            Some(p) if dom.is_set(j.id, p) => dom.cframe_property(j.id, "CFrame0"),
            _ => None,
        }
        .unwrap_or_else(|| relative_pose(dom, j.part0, j.part1));
    }
    if j.kind.holds_attachments() {
        let [f0, f1] = held_by(dom, j.id).map(|h| h.map_or(CFrame::IDENTITY, |(_, f)| f));
        let pose = match j.kind {
            JointKind::Animation | JointKind::Soft => posed_frame(dom, j.id),
            _ => CFrame::IDENTITY,
        };
        return f0 * pose * f1.inverse();
    }
    placing_frame(dom, j.id, "C0") * middle(dom, j) * placing_frame(dom, j.id, "C1").inverse()
}

pub(crate) fn rest_offset(dom: &Dom, j: &Joint) -> Option<CFrame> {
    match j.kind {
        JointKind::Animation | JointKind::Soft => {
            let [f0, f1] = held_by(dom, j.id).map(|h| h.map_or(CFrame::IDENTITY, |(_, f)| f));
            Some(f0 * f1.inverse())
        }
        JointKind::Motor | JointKind::Motor6D => {
            Some(placing_frame(dom, j.id, "C0") * placing_frame(dom, j.id, "C1").inverse())
        }
        _ => None,
    }
}

pub(crate) fn posed_frame(dom: &Dom, joint: InstanceId) -> CFrame {
    match dom.cframe_property(joint, "Transform") {
        Some(frame) if !frame.position.is_finite() || frame.rotation.is_nan() => frame,
        _ => held_frame(dom, joint, "Transform"),
    }
}

fn placing_frame(dom: &Dom, joint: InstanceId, name: &str) -> CFrame {
    match dom.cframe_property(joint, name) {
        Some(frame) if frame.rotation.is_nan() => frame,
        _ => held_frame(dom, joint, name),
    }
}

/// `b`'s pose in `a`'s frame, from their CFrames now.
fn relative_pose(dom: &Dom, a: InstanceId, b: InstanceId) -> CFrame {
    let cf = |p| dom.cframe_property(p, "CFrame").unwrap_or(CFrame::IDENTITY);
    cf(a).inverse() * cf(b)
}

/// Keep where WeldConstraint `weld` holds its parts now, in its hidden
/// `CFrame0`: Part1's pose in Part0's frame (read from saved files, where
/// it equals that). Roblox keeps it there rather than reading the parts
/// again, so a client given only an assembly's root still holds the rest
/// where the server does. Taken when a script sets Part0, Part1 or
/// Enabled, or moves one of its parts on its own (Inference: the parts
/// weld where they are then).
pub fn capture_weld(dom: &mut Dom, weld: InstanceId) -> Result<(), DomError> {
    let (Some(a), Some(b)) = (
        dom.ref_property(weld, "Part0"),
        dom.ref_property(weld, "Part1"),
    ) else {
        return Ok(());
    };
    let pose = relative_pose(dom, a, b);
    dom.set_property_by_name(weld, "CFrame0", Value::CFrame(pose))
}

/// The hinge frames on Part0 and Part1 (their Z axes are the hinge axis).
pub fn hinge_frames(dom: &Dom, j: &Joint) -> (CFrame, CFrame) {
    (held_frame(dom, j.id, "C0"), held_frame(dom, j.id, "C1"))
}

/// After `part` moved on its own (its Position or Orientation was set),
/// rewrite its side of each attached joint so the joint holds it where it
/// now is: Roblox moves only that part and updates C0 or C1.
pub fn reseat(dom: &mut Dom, part: InstanceId) -> Result<(), DomError> {
    for j in part_joints(dom, part) {
        if j.kind.holds_attachments() {
            continue;
        }
        if j.kind == JointKind::WeldConstraint {
            capture_weld(dom, j.id)?;
            continue;
        }
        let here = dom
            .cframe_property(part, "CFrame")
            .unwrap_or(CFrame::IDENTITY)
            .inverse();
        let m = middle(dom, &j);
        let (name, value) = if part == j.part1 {
            let c0 = held_frame(dom, j.id, "C0");
            (
                "C1",
                here * dom
                    .cframe_property(j.part0, "CFrame")
                    .unwrap_or(CFrame::IDENTITY)
                    * c0
                    * m,
            )
        } else {
            let c1 = held_frame(dom, j.id, "C1");
            (
                "C0",
                here * dom
                    .cframe_property(j.part1, "CFrame")
                    .unwrap_or(CFrame::IDENTITY)
                    * c1
                    * m.inverse(),
            )
        };
        dom.set_property_by_name(j.id, name, Value::CFrame(value))?;
    }
    Ok(())
}
