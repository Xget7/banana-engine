//! HumanoidRigDescription and DigitsRigDescription members
//! (docs/behavior/characters/rigs.md#rig-descriptions).

use crate::tests::*;

fn expect_in_command_bar(source: &str, expected: &[&str]) {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in("CommandBar", "CommandBar", source)
        .unwrap();
    assert_eq!(finish(&rt, 0), expected);
}

#[test]
fn set_joint_is_denied_to_game_scripts() {
    expect(
        r#"
        for _, class in {"HumanoidRigDescription", "DigitsRigDescription"} do
            local rig = Instance.new(class)
            print(pcall(function() rig:SetJoint(Enum.RigLabel.Root, Instance.new("Motor6D")) end))
            print(pcall(function() rig:SetJoint() end))
        end
        "#,
        0,
        &["false The current thread cannot call 'SetJoint' (lacking capability PluginOrOpenCloud)";
            4],
    );
}

#[test]
fn humanoid_rig_description_joint_names_and_lookup() {
    expect(
        r#"
        local rd = Instance.new("HumanoidRigDescription")
        local function list(t) return table.concat(t, ",") end
        print("all", list(rd:GetJointNames()))
        print("r15", list(rd:GetR15JointNames()))
        print("r6", list(rd:GetR6JointNames()))
        print("isEmpty", rd:GetJointFromName("Root"), rd:GetJointFromName("LeftUpperArm"))

        local shoulder = Instance.new("Motor6D")
        local knee = Instance.new("AnimationConstraint")
        local bone = Instance.new("Bone")
        rd.LeftShoulder = shoulder
        rd.LeftKnee = knee
        rd.Root = bone
        print("named", rd:GetJointFromName("LeftShoulder") == shoulder, rd:GetJointFromName("leftshoulder") == shoulder)
        print("part", rd:GetJointFromName("LeftUpperArm") == shoulder, rd:GetJointFromName("LEFTUPPERARM") == shoulder)
        print("example", rd:GetJointFromName("LeftLowerLeg") == knee, rd:GetJointFromName("lowerTorso") == bone)
        print("missing", rd:GetJointFromName("Nope"), rd:GetJointFromName(""), rd:GetJointFromName("LeftHand"))
        print("badMissing", pcall(function() return rd:GetJointFromName() end))
        print("badType", pcall(function() return rd:GetJointFromName({}) end))

        local names = rd:GetJointNames()
        names[1] = "Changed"
        print("fresh", rd:GetJointNames()[1], rd:GetR15JointNames()[1], rd:GetR6JointNames()[6])
        rd.LeftShoulder = nil
        print("cleared", rd:GetJointFromName("LeftShoulder"), rd:GetJointFromName("LeftUpperArm"))
        rd.LeftWrist = shoulder
        shoulder:Destroy()
        print("destroyed", rd:GetJointFromName("LeftWrist"), rd:GetJointFromName("LeftHand"))
        "#,
        0,
        &[
            "all Root,Waist,Spine,Chest,Neck,HeadBase,LeftClavicle,LeftShoulder,LeftElbow,LeftWrist,RightClavicle,RightShoulder,RightElbow,RightWrist,LeftHip,LeftKnee,LeftAnkle,LeftToeBase,RightHip,RightKnee,RightAnkle,RightToeBase",
            "r15 Root,Waist,Neck,LeftShoulder,LeftElbow,LeftWrist,RightShoulder,RightElbow,RightWrist,LeftHip,LeftKnee,LeftAnkle,RightHip,RightKnee,RightAnkle",
            "r6 Root,Neck,LeftShoulder,RightShoulder,LeftHip,RightHip",
            "isEmpty nil nil",
            "named true true",
            "part true true",
            "example true true",
            "missing nil nil nil",
            "badMissing false Argument 1 missing or nil",
            "badType true nil",
            "fresh Root Root RightHip",
            "cleared nil nil",
            "destroyed nil nil",
        ],
    );
}

#[test]
fn humanoid_rig_description_get_joint_follows_the_joint_through_destruction() {
    expect_in_command_bar(
        r#"
        local rd = Instance.new("HumanoidRigDescription")
        local joint = Instance.new("Motor6D")
        local folder = Instance.new("Folder")
        joint.Parent = folder
        local label = Enum.RigLabel.Chest
        rd:SetJoint(label, joint)
        local function state()
            return tostring(rd:GetJoint(label) == joint) .. "/" .. tostring(rd.Chest == joint)
        end
        print("set", state())
        joint.Parent = nil
        print("detach", state())
        joint:Destroy()
        print("destroy", state(), tostring(rd:GetJoint(label)), rawequal(rd:GetJoint(label), rd.Chest))
        rd:SetJoint(label, nil)
        print("clear", rd:GetJoint(label), rd.Chest)
        local replacement = Instance.new("Bone")
        rd:SetJoint(label, replacement)
        print("reuse", rd:GetJoint(label) == replacement, rd.Chest == replacement)
        rd:Destroy()
        folder:Destroy()
        "#,
        &[
            "set true/true",
            "detach true/true",
            "destroy true/true Motor6D true",
            "clear nil nil",
            "reuse true true",
        ],
    );
}

#[test]
fn humanoid_rig_description_supported_joint_members_and_denials() {
    expect_in_command_bar(
        r#"
        local rd = Instance.new("HumanoidRigDescription")
        local chest = Instance.new("Motor6D")
        rd:SetJoint(Enum.RigLabel.Chest, chest)
        print("get", rd:GetJoint(Enum.RigLabel.Chest) == chest, rd.Chest == chest)
        print("byName", rd:GetJoint("Chest") == chest)
        local labels = rd:GetR15JointLabels()
        print("r15labels", #labels, labels[1].Name, labels[15].Name, labels[1].EnumType == Enum.RigLabel)
        labels[1] = "Changed"
        print("r15fresh", rd:GetR15JointLabels()[1].Name)
        rd:SetJoint(Enum.RigLabel.Chest, nil)
        print("cleared", rd:GetJoint(Enum.RigLabel.Chest), rd.Chest)
        print("invalid", rd:GetJoint(Enum.RigLabel.Invalid))
        rd:SetJoint(Enum.RigLabel.Invalid, chest)
        print("invalidSet", rd.Chest)
        print("otherClass", pcall(function() rd:SetJoint(Enum.RigLabel.Index1, chest) end))
        local part = Instance.new("Part")
        rd:SetJoint(Enum.RigLabel.Spine, part)
        print("anyInstance", rd:GetJoint(Enum.RigLabel.Spine) == part)
        rd:SetJoint(Enum.RigLabel.Chest, chest)
        chest:Destroy()
        print("destroyed", rd:GetJoint(Enum.RigLabel.Chest))
        rd:SetTposeAdjustment(Enum.RigLabel.Waist, CFrame.new(1, 2, 3))
        print("tpose", rd.WaistTposeAdjustment == CFrame.new(1, 2, 3))
        print("tposeOther", pcall(function() rd:SetTposeAdjustment(Enum.RigLabel.Index1, CFrame.identity) end))
        print("badMissing", pcall(function() return rd:GetJoint() end))
        print("badCast", pcall(function() return rd:GetJoint({}) end))
        print("badEnum", pcall(function() return rd:GetJoint(Enum.Material.Wood) end))
        print("setMissing", pcall(function() rd:SetJoint(Enum.RigLabel.Root) end))
        print("setBadType", pcall(function() rd:SetJoint(Enum.RigLabel.Root, 5) end))
        print("tposeMissing", pcall(function() rd:SetTposeAdjustment(Enum.RigLabel.Root) end))
        print("tposeBad", pcall(function() rd:SetTposeAdjustment(Enum.RigLabel.Root, 5) end))
        for _, name in ipairs({"AutoRig", "GetContainedJointLabels", "GetJointLabels", "GetJointRangeMax", "GetJointRangeMin", "GetJointSize", "GetR6JointLabels", "GetTposeAdjustment", "SetJointRangeMax", "SetJointRangeMin", "SetJointSize", "ShowVolumes"}) do
            local ok, err = pcall(function() return rd[name] end)
            print("denied", name, ok, err)
        end
        "#,
        &[
            "get true true",
            "byName true",
            "r15labels 15 Root RightAnkle true",
            "r15fresh Root",
            "cleared nil nil",
            "invalid nil",
            "invalidSet nil",
            "otherClass true",
            "anyInstance true",
            "destroyed Motor6D",
            "tpose true",
            "tposeOther true",
            "badMissing false Argument 1 missing or nil",
            "badCast false Unable to cast Array to RigLabel",
            "badEnum false Unable to cast Material to RigLabel",
            "setMissing false Argument 2 missing or nil",
            "setBadType false Unable to cast value to Object",
            "tposeMissing false Argument 2 missing or nil",
            "tposeBad false Unable to cast double to CoordinateFrame",
            "denied AutoRig false The current thread cannot call 'AutoRig' (lacking capability RobloxScript)",
            "denied GetContainedJointLabels false The current thread cannot call 'GetContainedJointLabels' (lacking capability RobloxScript)",
            "denied GetJointLabels false The current thread cannot call 'GetJointLabels' (lacking capability RobloxScript)",
            "denied GetJointRangeMax false The current thread cannot call 'GetJointRangeMax' (lacking capability RobloxScript)",
            "denied GetJointRangeMin false The current thread cannot call 'GetJointRangeMin' (lacking capability RobloxScript)",
            "denied GetJointSize false The current thread cannot call 'GetJointSize' (lacking capability RobloxScript)",
            "denied GetR6JointLabels false The current thread cannot call 'GetR6JointLabels' (lacking capability RobloxScript)",
            "denied GetTposeAdjustment false The current thread cannot call 'GetTposeAdjustment' (lacking capability RobloxScript)",
            "denied SetJointRangeMax false The current thread cannot call 'SetJointRangeMax' (lacking capability RobloxScript)",
            "denied SetJointRangeMin false The current thread cannot call 'SetJointRangeMin' (lacking capability RobloxScript)",
            "denied SetJointSize false The current thread cannot call 'SetJointSize' (lacking capability RobloxScript)",
            "denied ShowVolumes false The current thread cannot call 'ShowVolumes' (lacking capability RobloxScript)",
        ],
    );
}

#[test]
fn digits_rig_description_set_joint_and_denials() {
    expect_in_command_bar(
        r#"
        local d = Instance.new("DigitsRigDescription")
        local bone = Instance.new("Bone")
        d:SetJoint(Enum.RigLabel.Index1, bone)
        print("set", d.Index1 == bone)
        d:SetJoint(Enum.RigLabel.Index1, nil)
        print("cleared", d.Index1)
        print("otherClass", pcall(function() d:SetJoint(Enum.RigLabel.Chest, bone) end))
        print("badLabel", pcall(function() d:SetJoint() end))
        print("badJoint", pcall(function() d:SetJoint(Enum.RigLabel.Index1, 5) end))
        for _, name in ipairs({"GetJoint", "GetJointLabels", "GetTposeAdjustment", "SetTposeAdjustment"}) do
            local ok, err = pcall(function() return d[name] end)
            print("denied", name, ok, err)
        end
        "#,
        &[
            "set true",
            "cleared nil",
            "otherClass true",
            "badLabel false Argument 1 missing or nil",
            "badJoint false Unable to cast value to Object",
            "denied GetJoint false The current thread cannot call 'GetJoint' (lacking capability RobloxScript)",
            "denied GetJointLabels false The current thread cannot call 'GetJointLabels' (lacking capability RobloxScript)",
            "denied GetTposeAdjustment false The current thread cannot call 'GetTposeAdjustment' (lacking capability RobloxScript)",
            "denied SetTposeAdjustment false The current thread cannot call 'SetTposeAdjustment' (lacking capability RobloxScript)",
        ],
    );
}

#[test]
fn digits_rig_description_controls_clamp_and_drive_finger_joints() {
    expect(
        r#"
        local d = Instance.new("DigitsRigDescription")
        local function vec(v) return string.format("%.2f,%.2f,%.2f", v.X, v.Y, v.Z) end
        print("default", vec(d:GetFingerControl(1)), vec(d:GetFingerControl(5)))
        print("tip", vec(d:GetFingerTip(1)), vec(d:GetFingerTip(5)))
        d:SetFingerControl(1, Vector3.new(0.5, 0, 0))
        print("unmapped", vec(d:GetFingerControl(1)))

        local j1 = Instance.new("Motor6D")
        local j2 = Instance.new("AnimationConstraint")
        local j3 = Instance.new("Bone")
        d.Index1 = j1
        d.Index2 = j2
        d.Index3 = j3
        d:SetFingerControl(2, Vector3.new(0, 0, 0))
        print("curl", d.Index1.Transform == CFrame.identity, d.Index2.Transform == CFrame.identity, d.Index3.Transform == CFrame.identity)
        d:SetFingerControl(2, Vector3.new(1, 0, 0))
        print("straight", d.Index1.Transform == CFrame.identity, d.Index2.Transform == CFrame.identity, d.Index3.Transform == CFrame.identity)
        d:SetFingerControl(2, Vector3.new(5, -3, 0.5))
        print("clamped", vec(d:GetFingerControl(2)))
        print("jointDone", d.Index1.Transform ~= CFrame.identity, d.Index2.Transform == CFrame.identity, d.Index3.Transform == CFrame.identity)

        local part = Instance.new("Part")
        part.CFrame = CFrame.new(0, 0, 0)
        d.Parent = part
        d.IndexSize = 1
        d:SetFingerTip(2, Vector3.new(0, 0, 0))
        print("tipZero", vec(d:GetFingerControl(2)))
        d:SetFingerTip(2, Vector3.new(3, 3, 0))
        print("tipClamped", vec(d:GetFingerControl(2)))

        print("badControl", pcall(function() return d:GetFingerControl({}) end))
        print("badTipIdx", pcall(function() return d:GetFingerTip(0) end))
        print("badIdx", pcall(function() return d:SetFingerControl(6, Vector3.zero) end))
        print("fraction", pcall(function() return d:SetFingerControl(2.5, Vector3.zero) end))
        print("badVec", pcall(function() d:SetFingerControl(2, "x") end))
        print("missingVec", pcall(function() d:SetFingerControl(2) end))
        print("badPoint", pcall(function() d:SetFingerTip(2, "x") end))
        print("missingPoint", pcall(function() d:SetFingerTip(2) end))
        "#,
        0,
        &[
            "default 0.00,0.00,0.00 0.00,0.00,0.00",
            "tip 0.00,0.00,0.00 0.00,0.00,0.00",
            "unmapped 0.50,0.00,0.00",
            "curl false false false",
            "straight true true true",
            "clamped 1.00,-1.00,0.50",
            "jointDone true true true",
            "tipZero 0.00,0.00,0.00",
            "tipClamped 1.00,0.71,0.71",
            "badControl false Unable to cast Array to int",
            "badTipIdx false fingerIndex must be an integer from 1 to 5",
            "badIdx false fingerIndex must be an integer from 1 to 5",
            "fraction false fingerIndex must be an integer from 1 to 5",
            "badVec false Unable to cast string to Vector3",
            "missingVec false Argument 2 missing or nil",
            "badPoint false Unable to cast string to Vector3",
            "missingPoint false Argument 2 missing or nil",
        ],
    );
}
