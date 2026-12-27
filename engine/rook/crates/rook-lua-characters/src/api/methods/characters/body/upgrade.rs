use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{CFrame, Value};
use rustc_hash::FxHashSet;

use crate::runtime::world::World;

const NO_COLLISIONS: [(&str, &str); 19] = [
    ("Head", "HumanoidRootPart"),
    ("Head", "LeftUpperArm"),
    ("Head", "RightUpperArm"),
    ("UpperTorso", "HumanoidRootPart"),
    ("UpperTorso", "LeftLowerArm"),
    ("UpperTorso", "RightLowerArm"),
    ("UpperTorso", "LeftUpperLeg"),
    ("UpperTorso", "RightUpperLeg"),
    ("UpperTorso", "LeftLowerLeg"),
    ("UpperTorso", "RightLowerLeg"),
    ("LowerTorso", "LeftUpperArm"),
    ("LowerTorso", "RightUpperArm"),
    ("LowerTorso", "LeftLowerLeg"),
    ("LowerTorso", "RightLowerLeg"),
    ("LeftUpperArm", "LeftHand"),
    ("RightUpperArm", "RightHand"),
    ("LeftUpperLeg", "LeftFoot"),
    ("LeftUpperLeg", "RightUpperLeg"),
    ("RightUpperLeg", "RightFoot"),
];

const SOCKETS: [(&str, f32, f32, [f32; 2]); 8] = [
    ("Neck", 48.784_13, 45.0, [-40.0, 40.0]),
    ("Waist", 17.472_995, 20.0, [-40.0, 20.0]),
    ("Shoulder", 54.994_476, 110.0, [-85.0, 85.0]),
    ("Elbow", 71.228_67, 20.0, [5.0, 120.0]),
    ("Wrist", 72.324_82, 30.0, [-10.0, 10.0]),
    ("Hip", 26.075_597, 40.0, [-5.0, 80.0]),
    ("Knee", 76.465, 5.0, [-120.0, -5.0]),
    ("Ankle", 114.490_64, 10.0, [-10.0, 10.0]),
];

const LEFT_SHOULDER: [[f32; 9]; 2] = [
    [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0],
    [0.0, -1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0],
];

const RIGHT_SHOULDER: [[f32; 9]; 2] = [
    [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    [0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Upgrade {
    R6,
    R15,
}

pub(super) fn of(dom: &Dom, humanoid: InstanceId) -> Option<Upgrade> {
    let rollout = dom
        .find_service("StarterPlayer")
        .and_then(|s| dom.enum_item_property(s, "AvatarJointUpgrade"));
    if rollout != Some("Enabled") {
        return None;
    }
    match dom.enum_item_property(humanoid, "RigType") {
        Some("R6") => Some(Upgrade::R6),
        Some("R15") => Some(Upgrade::R15),
        _ => None,
    }
}

pub(super) fn animation_joints(dom: &Dom, model: InstanceId) -> FxHashSet<InstanceId> {
    in_order(dom, model).into_iter().collect()
}

fn in_order(dom: &Dom, model: InstanceId) -> Vec<InstanceId> {
    let mut joints = dom.descendants(model);
    joints.retain(|&d| dom.class_name(d) == "AnimationConstraint");
    joints
}

pub(super) fn sockets(
    w: &mut World,
    model: InstanceId,
    before: &FxHashSet<InstanceId>,
) -> Result<(), DomError> {
    for joint in in_order(&w.dom, model) {
        let name = w.dom.name(joint).to_owned();
        let side = ["Left", "Right"]
            .into_iter()
            .find(|side| name.starts_with(side));
        let base = side.map_or(name.as_str(), |side| &name[side.len()..]);
        let Some(&(_, torque, upper, twist)) = SOCKETS.iter().find(|s| s.0 == base) else {
            continue;
        };
        let end = |property| w.dom.ref_property(joint, property);
        let (Some(a), Some(b)) = (end("Attachment0"), end("Attachment1")) else {
            continue;
        };
        let Some(outer) = w.dom.parent(b) else {
            continue;
        };
        let socket_name = format!("{name}BallSocket");
        match w.dom.find_first_child(outer, &socket_name, false) {
            Some(socket) if lost(&w.dom, socket, ["Attachment0", "Attachment1"]) => {
                w.dom.destroy(socket)?;
            }
            Some(_) => continue,
            None if before.contains(&joint) => continue,
            None => {}
        }
        let friction = torque * w.physics.part_mass(&w.dom, outer);
        let dom = &mut w.dom;
        let ends = match side.filter(|_| base == "Shoulder") {
            Some(side) => {
                let [first, second] = if side == "Left" {
                    LEFT_SHOULDER
                } else {
                    RIGHT_SHOULDER
                };
                [rotation(dom, a, first)?, rotation(dom, b, second)?]
            }
            None => [a, b],
        };
        let socket = dom.create_by_name("BallSocketConstraint")?;
        dom.set_name(socket, socket_name)?;
        for (property, value) in [
            ("Attachment0", Value::Ref(Some(ends[0].to_ref()))),
            ("Attachment1", Value::Ref(Some(ends[1].to_ref()))),
            ("LimitsEnabled", Value::Bool(true)),
            ("UpperAngle", Value::Float32(upper)),
            ("TwistLimitsEnabled", Value::Bool(true)),
            ("TwistLowerAngle", Value::Float32(twist[0])),
            ("TwistUpperAngle", Value::Float32(twist[1])),
            ("MaxFrictionTorqueXml", Value::Float32(friction)),
            ("Restitution", Value::Float32(0.0)),
            ("Radius", Value::Float32(0.15)),
        ] {
            dom.set_property_by_name(socket, property, value)?;
        }
        dom.set_parent(socket, Some(outer))?;
    }
    Ok(())
}

fn lost(dom: &Dom, joint: InstanceId, ends: [&str; 2]) -> bool {
    ends.into_iter().any(|end| {
        dom.ref_property(joint, end)
            .is_some_and(|held| dom.is_destroyed(held))
    })
}

fn rotation(dom: &mut Dom, attachment: InstanceId, turn: [f32; 9]) -> Result<InstanceId, DomError> {
    if let Some(held) = dom.find_first_child(attachment, "JointRotation", false) {
        return Ok(held);
    }
    let held = dom.create_by_name("Attachment")?;
    dom.set_name(held, "JointRotation".to_owned())?;
    let [a, b, c, d, e, f, g, h, i] = turn;
    let frame = CFrame::from_components([0.0, 0.0, 0.0, a, b, c, d, e, f, g, h, i]);
    dom.set_property_by_name(held, "CFrame", Value::CFrame(frame))?;
    dom.set_parent(held, Some(attachment))?;
    Ok(held)
}

pub(super) fn animation_joint(
    dom: &mut Dom,
    name: &str,
    a: InstanceId,
    b: InstanceId,
    parent: InstanceId,
) -> Result<(), DomError> {
    let joint = dom.create_by_name("AnimationConstraint")?;
    dom.set_name(joint, name.to_owned())?;
    dom.set_property_by_name(joint, "IsKinematic", Value::Bool(true))?;
    dom.set_property_by_name(joint, "MaxForce", Value::Float32(0.0))?;
    dom.set_property_by_name(joint, "MaxTorque", Value::Float32(3000.0))?;
    dom.set_property_by_name(joint, "Attachment0", Value::Ref(Some(a.to_ref())))?;
    dom.set_property_by_name(joint, "Attachment1", Value::Ref(Some(b.to_ref())))?;
    dom.set_parent(joint, Some(parent))
}

pub(super) fn no_collisions(
    dom: &mut Dom,
    model: InstanceId,
    upgrade: Upgrade,
) -> Result<(), DomError> {
    let pairs = match upgrade {
        Upgrade::R6 => &NO_COLLISIONS[..1],
        Upgrade::R15 => &NO_COLLISIONS[..],
    };
    for &(first, second) in pairs {
        let find = |name| {
            dom.find_first_child(model, name, false)
                .filter(|&p| dom.is_a(p, "BasePart"))
        };
        let (Some(part0), Some(part1)) = (find(first), find(second)) else {
            continue;
        };
        let held = [part0, part1]
            .into_iter()
            .flat_map(|p| dom.children(p))
            .any(|&c| {
                let ends = ["Part0", "Part1"].map(|end| dom.ref_property(c, end));
                dom.class_name(c) == "NoCollisionConstraint"
                    && (ends == [Some(part0), Some(part1)] || ends == [Some(part1), Some(part0)])
            });
        if held {
            continue;
        }
        let name = format!("{second}NoCollision");
        let stale = dom.find_first_child(part0, &name, false).filter(|&c| {
            dom.class_name(c) == "NoCollisionConstraint" && lost(dom, c, ["Part0", "Part1"])
        });
        if let Some(stale) = stale {
            dom.destroy(stale)?;
        }
        let constraint = dom.create_by_name("NoCollisionConstraint")?;
        dom.set_name(constraint, name)?;
        dom.set_property_by_name(constraint, "Part0", Value::Ref(Some(part0.to_ref())))?;
        dom.set_property_by_name(constraint, "Part1", Value::Ref(Some(part1.to_ref())))?;
        dom.set_parent(constraint, Some(part0))?;
    }
    Ok(())
}
