//! HumanoidRigDescription and DigitsRigDescription members
//! (docs/behavior/characters/rigs.md#rig-descriptions).

use crate::tests::*;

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
            "badType false invalid argument #1 to 'GetJointFromName' (string expected, got table)",
            "fresh Root Root RightHip",
            "cleared nil nil",
            "destroyed nil nil",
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
            "default 1.00,0.00,0.00 1.00,0.00,0.00",
            "tip 0.00,0.00,0.00 0.00,0.00,0.00",
            "unmapped 0.50,0.00,0.00",
            "curl false false false",
            "straight true true true",
            "clamped 1.00,-1.00,0.50",
            "jointDone true true true",
            "tipZero 0.00,0.00,0.00",
            "tipClamped 1.00,0.71,0.71",
            "badControl false invalid argument #1 to 'GetFingerControl' (number expected, got table)",
            "badTipIdx false fingerIndex must be an integer from 1 to 5",
            "badIdx false fingerIndex must be an integer from 1 to 5",
            "fraction false fingerIndex must be an integer from 1 to 5",
            "badVec false invalid argument #2 to 'SetFingerControl' (Vector3 expected, got string)",
            "missingVec false Argument 2 missing or nil",
            "badPoint false invalid argument #2 to 'SetFingerTip' (Vector3 expected, got string)",
            "missingPoint false Argument 2 missing or nil",
        ],
    );
}
