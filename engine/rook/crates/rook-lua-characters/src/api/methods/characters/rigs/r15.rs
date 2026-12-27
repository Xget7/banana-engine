use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{CFrame, Color3, Value};

use super::{add, vector};

const PARTS: [(&str, [f32; 3], [f32; 3], bool); 16] = [
    ("HumanoidRootPart", [2.0, 2.0, 1.0], [0.0, 0.0, 0.0], true),
    ("LowerTorso", [2.0, 0.4, 1.0], [0.0, -0.8, 0.0], true),
    ("UpperTorso", [2.0, 1.6, 1.0], [0.0, 0.2, 0.0], true),
    ("Head", [1.2, 1.2, 1.2], [0.0, 1.6, 0.0], true),
    ("LeftUpperArm", [1.0, 1.169, 1.0], [-1.5, 0.4, 0.0], false),
    ("LeftLowerArm", [1.0, 1.052, 1.0], [-1.5, -0.2, 0.0], false),
    ("LeftHand", [1.0, 0.3, 1.0], [-1.5, -0.85, 0.0], false),
    ("RightUpperArm", [1.0, 1.169, 1.0], [1.5, 0.4, 0.0], false),
    ("RightLowerArm", [1.0, 1.052, 1.0], [1.5, -0.2, 0.0], false),
    ("RightHand", [1.0, 0.3, 1.0], [1.5, -0.85, 0.0], false),
    ("LeftUpperLeg", [1.0, 1.217, 1.0], [-0.5, -1.4, 0.0], false),
    ("LeftLowerLeg", [1.0, 1.193, 1.0], [-0.5, -2.25, 0.0], false),
    ("LeftFoot", [1.0, 0.3, 1.0], [-0.5, -2.85, 0.0], false),
    ("RightUpperLeg", [1.0, 1.217, 1.0], [0.5, -1.4, 0.0], false),
    ("RightLowerLeg", [1.0, 1.193, 1.0], [0.5, -2.25, 0.0], false),
    ("RightFoot", [1.0, 0.3, 1.0], [0.5, -2.85, 0.0], false),
];

const JOINTS: [(&str, &str, &str, [f32; 3]); 15] = [
    ("Root", "HumanoidRootPart", "LowerTorso", [0.0, -1.0, 0.0]),
    ("Waist", "LowerTorso", "UpperTorso", [0.0, -0.6, 0.0]),
    ("Neck", "UpperTorso", "Head", [0.0, 1.0, 0.0]),
    (
        "LeftShoulder",
        "UpperTorso",
        "LeftUpperArm",
        [-1.0, 0.75, 0.0],
    ),
    (
        "LeftElbow",
        "LeftUpperArm",
        "LeftLowerArm",
        [-1.5, 0.1, 0.0],
    ),
    ("LeftWrist", "LeftLowerArm", "LeftHand", [-1.5, -0.7, 0.0]),
    (
        "RightShoulder",
        "UpperTorso",
        "RightUpperArm",
        [1.0, 0.75, 0.0],
    ),
    (
        "RightElbow",
        "RightUpperArm",
        "RightLowerArm",
        [1.5, 0.1, 0.0],
    ),
    ("RightWrist", "RightLowerArm", "RightHand", [1.5, -0.7, 0.0]),
    ("LeftHip", "LowerTorso", "LeftUpperLeg", [-0.5, -1.0, 0.0]),
    (
        "LeftKnee",
        "LeftUpperLeg",
        "LeftLowerLeg",
        [-0.5, -1.8, 0.0],
    ),
    ("LeftAnkle", "LeftLowerLeg", "LeftFoot", [-0.5, -2.75, 0.0]),
    ("RightHip", "LowerTorso", "RightUpperLeg", [0.5, -1.0, 0.0]),
    (
        "RightKnee",
        "RightUpperLeg",
        "RightLowerLeg",
        [0.5, -1.8, 0.0],
    ),
    (
        "RightAnkle",
        "RightLowerLeg",
        "RightFoot",
        [0.5, -2.75, 0.0],
    ),
];

const ATTACHMENTS: [(&str, &str, [f32; 3]); 18] = [
    ("Head", "HairAttachment", [0.0, 0.6, 0.0]),
    ("Head", "HatAttachment", [0.0, 0.6, 0.0]),
    ("Head", "FaceFrontAttachment", [0.0, 0.0, -0.6]),
    ("Head", "FaceCenterAttachment", [0.0, 0.0, 0.0]),
    ("UpperTorso", "NeckAttachment", [0.0, 0.8, 0.0]),
    ("UpperTorso", "BodyFrontAttachment", [0.0, -0.2, -0.5]),
    ("UpperTorso", "BodyBackAttachment", [0.0, -0.2, 0.5]),
    ("UpperTorso", "LeftCollarAttachment", [-1.0, 0.8, 0.0]),
    ("UpperTorso", "RightCollarAttachment", [1.0, 0.8, 0.0]),
    ("LowerTorso", "WaistFrontAttachment", [0.0, -0.2, -0.5]),
    ("LowerTorso", "WaistCenterAttachment", [0.0, -0.2, 0.0]),
    ("LowerTorso", "WaistBackAttachment", [0.0, -0.2, 0.5]),
    ("LeftUpperArm", "LeftShoulderAttachment", [0.0, 0.58, 0.0]),
    ("LeftHand", "LeftGripAttachment", [0.0, -0.15, 0.0]),
    ("RightUpperArm", "RightShoulderAttachment", [0.0, 0.58, 0.0]),
    ("RightHand", "RightGripAttachment", [0.0, -0.15, 0.0]),
    ("LeftFoot", "LeftFootAttachment", [0.0, -0.15, 0.0]),
    ("RightFoot", "RightFootAttachment", [0.0, -0.15, 0.0]),
];

pub(super) fn r15(dom: &mut Dom) -> Result<InstanceId, DomError> {
    let model = dom.create_by_name("Model")?;
    let mut parts = Vec::new();
    for (name, size, at, collide) in PARTS {
        let class = match name {
            "HumanoidRootPart" => "Part",
            _ => "MeshPart",
        };
        let part = add(
            dom,
            class,
            name,
            model,
            &[
                ("Size", vector(size)),
                ("CFrame", Value::CFrame(CFrame::from_position(at.into()))),
                ("CanCollide", Value::Bool(collide)),
                ("Color", Value::Color3(Color3::from_rgb(163, 162, 165))),
            ],
        )?;
        parts.push((name, part, glam::Vec3::from(at)));
    }
    let find = |name: &str| {
        parts
            .iter()
            .find(|(n, ..)| *n == name)
            .map(|&(_, id, at)| (id, at))
            .ok_or(DomError::Stale)
    };
    let (root, _) = find("HumanoidRootPart")?;
    dom.set_property_by_name(root, "Transparency", Value::Float32(1.0))?;
    for (holder, name, at) in ATTACHMENTS {
        attach(dom, find(holder)?.0, name, at.into())?;
    }
    for (name, part0, part1, at) in JOINTS {
        let ((first, from), (second, to)) = (find(part0)?, find(part1)?);
        let (c0, c1) = (glam::Vec3::from(at) - from, glam::Vec3::from(at) - to);
        let attachment = format!("{name}RigAttachment");
        attach(dom, first, &attachment, c0)?;
        attach(dom, second, &attachment, c1)?;
        add(
            dom,
            "Motor6D",
            name,
            second,
            &[
                ("Part0", Value::Ref(Some(first.to_ref()))),
                ("Part1", Value::Ref(Some(second.to_ref()))),
                ("C0", Value::CFrame(CFrame::from_position(c0))),
                ("C1", Value::CFrame(CFrame::from_position(c1))),
            ],
        )?;
    }
    add(
        dom,
        "Humanoid",
        "Humanoid",
        model,
        &[
            ("RigType", Value::Enum(1)),
            ("HipHeight", Value::Float32(2.0)),
        ],
    )?;
    Ok(model)
}

fn attach(dom: &mut Dom, part: InstanceId, name: &str, at: glam::Vec3) -> Result<(), DomError> {
    let frame = Value::CFrame(CFrame::from_position(at));
    add(dom, "Attachment", name, part, &[("CFrame", frame)]).map(drop)
}
