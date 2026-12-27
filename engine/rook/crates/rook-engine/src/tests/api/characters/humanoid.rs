use crate::tests::api::*;

const JOINT_UPGRADE: &str = r#"
local JOINTS = {
    {"Root", "HumanoidRootPart", "LowerTorso"}, {"Waist", "LowerTorso", "UpperTorso"},
    {"Neck", "UpperTorso", "Head"},
}
for _, side in {"Left", "Right"} do
    for _, joint in {
        {"Shoulder", "UpperTorso", "UpperArm"}, {"Elbow", "UpperArm", "LowerArm"},
        {"Wrist", "LowerArm", "Hand"}, {"Hip", "LowerTorso", "UpperLeg"},
        {"Knee", "UpperLeg", "LowerLeg"}, {"Ankle", "LowerLeg", "Foot"},
    } do
        local from = string.find(joint[2], "Torso") and joint[2] or side .. joint[2]
        table.insert(JOINTS, {side .. joint[1], from, side .. joint[3]})
    end
end
local m, h, parts = Instance.new("Model"), Instance.new("Humanoid"), {}
h.RigType = Enum.HumanoidRigType.R15
h.Parent = m
local SIZES = {
    HumanoidRootPart = Vector3.new(2, 2, 1), LowerTorso = Vector3.new(2.25, 0.5, 1.25),
    UpperTorso = Vector3.new(2.25, 1.5, 1.25), Head = Vector3.new(1.25, 1.25, 1.25),
    UpperArm = Vector3.new(0.75, 1.25, 0.75), LowerArm = Vector3.new(0.75, 1, 0.75),
    Hand = Vector3.new(0.75, 0.25, 0.75), UpperLeg = Vector3.new(0.75, 1.25, 0.75),
    LowerLeg = Vector3.new(0.75, 1.25, 0.75), Foot = Vector3.new(0.75, 0.25, 0.75),
}
local function part(name)
    if not parts[name] then
        local p = Instance.new("Part")
        p.Size = SIZES[name] or SIZES[(string.gsub(string.gsub(name, "^Left", ""), "^Right", ""))]
        p.Name, p.Parent, parts[name] = name, m, p
    end
    return parts[name]
end
for i, joint in JOINTS do
    for end_, name in {joint[2], joint[3]} do
        local a = Instance.new("Attachment")
        a.Name = joint[1] .. "RigAttachment"
        a.Position = Vector3.new(0, 3 - 2 * end_, 0)
        a.Parent = part(name)
    end
end
parts.HumanoidRootPart.Anchored = true
m.Parent = workspace
local function all()
    local found = {}
    for _, d in m:GetDescendants() do
        if d:IsA("Motor6D") or d:IsA("Constraint") or d:IsA("NoCollisionConstraint")
            or d.Name == "JointRotation" then
            table.insert(found, d)
        end
    end
    return found
end
local function report(label)
    local counts = {Motor6D = 0, AnimationConstraint = 0, BallSocketConstraint = 0,
        NoCollisionConstraint = 0, Attachment = 0}
    for _, d in all() do
        counts[d.ClassName] += 1
    end
    local joined = 0
    for _, p in parts do
        joined += if p.AssemblyRootPart == parts.HumanoidRootPart then 1 else 0
    end
    print(label, counts.Motor6D, counts.AnimationConstraint, counts.BallSocketConstraint,
        counts.NoCollisionConstraint, joined)
end
local function rebuild(label)
    h:BuildRigFromAttachments()
    local first = all()
    h:BuildRigFromAttachments()
    local same = #first == #all()
    for _, d in first do
        same = same and d.Parent ~= nil
    end
    report(label)
    print(label, "kept", same)
end
"#;

fn joint_upgrade_runtime(rollout: Option<u32>, script: &str) -> Runtime {
    let property = rollout.map_or_else(String::new, |value| {
        format!(r#"<token name="AvatarJointUpgrade_SerializedRollout">{value}</token>"#)
    });
    let file = format!(
        r#"<roblox version="4"><Item class="StarterPlayer" referent="RBX1"><Properties>{property}</Properties></Item></roblox>"#
    );
    let loaded = rook_formats::load(file.as_bytes()).unwrap();
    let mut dom = Dom::new();
    let root = dom.root();
    rook_formats::into_dom(loaded.dom, &mut dom, root);
    let rt = new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        &format!("{JOINT_UPGRADE}{script}"),
        None,
    )
    .unwrap();
    rt
}

#[test]
fn breaking_an_upgraded_rig_keeps_its_sockets_for_the_next_build() {
    let script = r#"
        h:BuildRigFromAttachments()
        local function retained()
            local found = {}
            for _, d in all() do
                if not d:IsA("AnimationConstraint") then
                    table.insert(found, d)
                end
            end
            return found
        end
        local held = retained()
        m:BreakJoints()
        report("broken")
        h:BuildRigFromAttachments()
        local same = #held == #retained()
        for _, d in held do
            same = same and d.Parent ~= nil
        end
        report("rebuilt")
        print(same)
        local hat, handle = Instance.new("Accessory"), Instance.new("Part")
        handle.Name, handle.Parent = "Handle", hat
        for _, owner in {parts.Head, handle} do
            local a = Instance.new("Attachment")
            a.Name, a.Parent = "HatAttachment", owner
        end
        h:AddAccessory(hat)
        m:BreakJoints()
        local joint = handle:FindFirstChildOfClass("RigidConstraint")
        print(joint and joint.Name, handle.AssemblyRootPart == parts.Head.AssemblyRootPart)
        "#;
    let rt = joint_upgrade_runtime(Some(2), script);
    assert_eq!(
        finish(&rt, 0),
        [
            "broken 0 0 14 19 1",
            "rebuilt 0 15 14 19 16",
            "true",
            "AccessoryRigidConstraint true"
        ]
    );
}
