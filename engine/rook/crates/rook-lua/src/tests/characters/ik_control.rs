//! IKControl members (docs/behavior/characters/ik-control.md).

use crate::tests::*;

const RIG: &str = r#"
local function vec(v) return string.format("%.3f,%.3f,%.3f", v.X, v.Y, v.Z) end
local function cf(c) return vec(c.Position) end
local function part(parent, name, x, y, z)
    local p = Instance.new("Part")
    p.Name = name
    p.Anchored = true
    p.CFrame = CFrame.new(x, y, z)
    p.Parent = parent
    return p
end
local function motor(name, parent, child)
    local j = Instance.new("Motor6D")
    j.Name = name
    j.Part0 = parent
    j.Part1 = child
    j.Parent = parent
    return j
end
"#;

#[test]
fn ik_control_argument_and_access_rules() {
    expect(
        r#"
        local ik = Instance.new("IKControl")
        print("badWorld", pcall(function() return ik:GetNodeWorldCFrame({}) end))
        print("badLocal", pcall(function() return ik:GetNodeLocalCFrame("x") end))
        print("nilIndex", pcall(function() return ik:GetNodeWorldCFrame(nil) end))
        print("floatIndex", ik:GetNodeWorldCFrame(1.9) == CFrame.identity)
        print("repeat", ik:GetChainCount(), ik:GetChainCount(), ik:GetRawFinalTarget() == ik:GetRawFinalTarget())
        print("solve", pcall(function() return ik:Solve() end))
        "#,
        0,
        &[
            "badWorld false Unable to cast Array to int",
            "badLocal false Unable to cast string to int",
            "nilIndex false Argument 1 missing or nil",
            "floatIndex true",
            "repeat 0 0 true",
            "solve false The current thread cannot call 'Solve' (lacking capability RobloxScript)",
        ],
    );
}

const ARM: &str = r#"
local model = Instance.new("Model")
model.Parent = workspace
local upper = part(model, "LeftUpperArm", 0, 2, 0)
local lower = part(model, "LeftLowerArm", 0, 1, 0)
local hand = part(model, "LeftHand", 0, 0, 0)
local elbow = motor("LeftElbow", upper, lower)
local wrist = motor("LeftWrist", lower, hand)
local humanoid = Instance.new("Humanoid")
humanoid.Parent = model
local ik = Instance.new("IKControl")
ik.Parent = humanoid
local target = Instance.new("Attachment")
target.Parent = hand
target.CFrame = CFrame.new(10, 0, 0)
"#;

#[test]
fn an_ik_chain_is_the_joints_between_its_ends_posed_from_the_root() {
    expect(
        &format!(
            r#"
        {RIG}{ARM}
        print("defaults", ik.Type == Enum.IKControlType.Transform, ik.Weight, ik.SmoothTime, ik.Enabled, ik.Priority)
        print("offsets", ik.Offset == CFrame.identity, ik.EndEffectorOffset == CFrame.identity)
        print("empty", ik:GetChainCount(), ik:GetChainLength(), cf(ik:GetNodeWorldCFrame(1)), cf(ik:GetRawFinalTarget()))
        ik.ChainRoot = upper
        ik.EndEffector = hand
        print("chain", ik:GetChainCount(), ik:GetChainLength())
        for i = 1, 4 do print("world", i, cf(ik:GetNodeWorldCFrame(i))) end
        for i = 1, 4 do print("local", i, cf(ik:GetNodeLocalCFrame(i))) end
        print("range", cf(ik:GetNodeWorldCFrame(0)), cf(ik:GetNodeWorldCFrame(5)), cf(ik:GetNodeWorldCFrame(-1)), cf(ik:GetNodeLocalCFrame(0)))
        print("textIndex", pcall(function() return ik:GetNodeWorldCFrame("1") end))
        print("missingIndex", pcall(function() return ik:GetNodeWorldCFrame() end))
        ik.EndEffector = wrist
        print("jointEnd", ik:GetChainCount(), ik:GetChainLength(), cf(ik:GetNodeWorldCFrame(3)))
        local attachment = Instance.new("Attachment")
        attachment.Parent = upper
        ik.ChainRoot = attachment
        ik.EndEffector = hand
        print("attachmentRoot", ik:GetChainCount(), ik:GetChainLength(), cf(ik:GetNodeWorldCFrame(1)))
        ik.ChainRoot = upper
        ik.EndEffector = lower
        print("short", ik:GetChainCount(), ik:GetChainLength())
        ik.EndEffector = model
        print("bad", ik:GetChainCount(), ik:GetChainLength(), cf(ik:GetNodeWorldCFrame(1)))
        ik.EndEffector = hand
        upper:Destroy()
        print("destroyedRoot", ik:GetChainCount(), ik:GetChainLength(), cf(ik:GetNodeWorldCFrame(1)))
        "#
        ),
        0,
        &[
            "defaults true 1 0.05000000074505806 true 0",
            "offsets true true",
            "empty 0 0 0.000,0.000,0.000 0.000,0.000,0.000",
            "chain 1 0",
            "world 1 0.000,2.000,0.000",
            "world 2 0.000,2.000,0.000",
            "world 3 0.000,0.000,0.000",
            "world 4 0.000,0.000,0.000",
            "local 1 0.000,2.000,0.000",
            "local 2 0.000,0.000,0.000",
            "local 3 0.000,0.000,0.000",
            "local 4 0.000,0.000,0.000",
            "range 0.000,0.000,0.000 0.000,0.000,0.000 0.000,0.000,0.000 0.000,0.000,0.000",
            "textIndex true 0, 2, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "missingIndex false Argument 1 missing or nil",
            "jointEnd 1 0 0.000,0.000,0.000",
            "attachmentRoot 1 0 0.000,2.000,0.000",
            "short 0 0",
            "bad 0 0 0.000,0.000,0.000",
            "destroyedRoot 1 0 0.000,2.000,0.000",
        ],
    );
}

#[test]
fn ik_chain_nodes_follow_the_joint_offsets_and_transforms() {
    expect(
        &format!(
            r#"
        {RIG}{ARM}
        for _, joint in {{ elbow, wrist }} do
            joint.C0 = CFrame.new(0, -0.5, 0)
            joint.C1 = CFrame.new(0, 0.5, 0)
        end
        ik.ChainRoot = upper
        ik.EndEffector = hand
        print("rest", ik:GetChainLength(), cf(ik:GetNodeWorldCFrame(1)), cf(ik:GetNodeWorldCFrame(2)), cf(ik:GetNodeLocalCFrame(2)))
        elbow.Transform = CFrame.Angles(0, 0, math.pi / 2)
        print("bent", string.format("%.3f", ik:GetChainLength()), cf(ik:GetNodeWorldCFrame(2)))
        ik.ChainRoot = hand
        ik.EndEffector = upper
        print("reversed", ik:GetChainCount(), cf(ik:GetNodeWorldCFrame(1)))
        "#
        ),
        0,
        &[
            "rest 1 0.000,1.500,0.000 0.000,0.500,0.000 0.000,-1.000,0.000",
            "bent 1.000 1.000,1.500,0.000",
            "reversed 1 0.000,0.500,0.000",
        ],
    );
}

#[test]
fn ik_nodes_take_a_joint_frame_with_no_rotation_as_unturned() {
    expect(
        &format!(
            r#"
        {RIG}{ARM}
        local flat = CFrame.new(0, -0.5, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0)
        elbow.C0 = flat
        elbow.C1 = flat
        elbow.Transform = flat
        local up = elbow.C0.UpVector.X
        print(up ~= up)
        ik.ChainRoot = upper
        ik.EndEffector = hand
        for i = 1, 4 do print(i, ik:GetNodeWorldCFrame(i)) end
        ik.EndEffector = elbow
        print("joint", ik:GetNodeWorldCFrame(3))
        "#
        ),
        0,
        &[
            "true",
            "1 0, 1.5, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "2 0, 1.5, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "3 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "4 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "joint 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
        ],
    );
}

#[test]
fn ik_targets_stay_identity_until_an_animator_solves_the_control() {
    expect(
        &format!(
            r#"
        {RIG}{ARM}
        ik.ChainRoot = upper
        ik.EndEffector = hand
        ik.Target = target
        ik.SmoothTime = 0
        local function targets(label)
            print(label, cf(ik:GetRawFinalTarget()), cf(ik:GetSmoothedFinalTarget()))
        end
        targets("same frame")
        task.wait()
        task.wait()
        targets("no animator")
        "#
        ),
        10,
        &[
            "same frame 0.000,0.000,0.000 0.000,0.000,0.000",
            "no animator 0.000,0.000,0.000 0.000,0.000,0.000",
        ],
    );
}

#[test]
fn ik_targets_are_taken_and_smoothed_at_each_animation_step() {
    expect(
        &format!(
            r#"
        {RIG}{ARM}
        local animator = Instance.new("Animator")
        animator.Parent = humanoid
        local clip = Instance.new("Animation")
        clip.AnimationId = "rbxassetid://0"
        animator:LoadAnimation(clip)
        ik.ChainRoot = upper
        ik.EndEffector = hand
        ik.Target = target
        ik.SmoothTime = 0
        task.wait()
        print("raw", cf(ik:GetRawFinalTarget()), cf(ik:GetSmoothedFinalTarget()))
        ik.Weight = 0.5
        print("unsolved", cf(ik:GetRawFinalTarget()))
        task.wait()
        print("half", cf(ik:GetRawFinalTarget()))
        ik.Weight = 0
        task.wait()
        print("none", cf(ik:GetRawFinalTarget()))
        ik.Weight = 2
        task.wait()
        print("clamped", cf(ik:GetRawFinalTarget()))
        ik.Weight = 1
        ik.Offset = CFrame.new(0, 1, 0)
        task.wait()
        print("offset", cf(ik:GetRawFinalTarget()))
        ik.EndEffectorOffset = CFrame.new(0, 0, 2)
        task.wait()
        print("effectorOffset", cf(ik:GetRawFinalTarget()))
        ik.Offset = CFrame.identity
        ik.EndEffectorOffset = CFrame.identity
        ik.Type = Enum.IKControlType.LookAt
        task.wait()
        print("lookAt", cf(ik:GetRawFinalTarget()), vec(ik:GetRawFinalTarget().LookVector))
        ik.Type = Enum.IKControlType.Transform
        target.CFrame = CFrame.identity
        task.wait()
        ik.SmoothTime = 0.1
        target.CFrame = CFrame.new(100, 0, 0)
        task.wait()
        print("smoothOneFrame", cf(ik:GetRawFinalTarget()), cf(ik:GetSmoothedFinalTarget()))
        task.wait(2)
        print("smoothSettled", cf(ik:GetSmoothedFinalTarget()))
        "#
        ),
        200,
        &[
            "raw 10.000,0.000,0.000 10.000,0.000,0.000",
            "unsolved 10.000,0.000,0.000",
            "half 5.000,0.000,0.000",
            "none 0.000,0.000,0.000",
            "clamped 10.000,0.000,0.000",
            "offset 10.000,1.000,0.000",
            "effectorOffset 10.000,1.000,-2.000",
            "lookAt 10.000,0.000,0.000 -0.000,-0.000,-1.000",
            "smoothOneFrame 100.000,0.000,0.000 4.462,0.000,0.000",
            "smoothSettled 100.000,0.000,0.000",
        ],
    );
}

const SOLVED_RIG: &str = r#"
local function cf(c)
    local text = string.format("%.3f,%.3f,%.3f", c.Position.X, c.Position.Y, c.Position.Z)
    return (string.gsub(text, "%-0%.000", "0.000"))
end
local function part(parent, name, x, y, z)
    local p = Instance.new("Part")
    p.Name = name
    p.Anchored = true
    p.CFrame = CFrame.new(x, y, z)
    p.Parent = parent
    return p
end
local function motor(name, parent, part0, part1, c0)
    local j = Instance.new("Motor6D")
    j.Name = name
    j.Part0 = part0
    j.Part1 = part1
    j.C0 = c0 or CFrame.identity
    j.C1 = CFrame.identity
    j.Parent = parent
    return j
end
local model = Instance.new("Model")
model.Parent = workspace
local upper = part(model, "UpperArm", 0, 0, 0)
upper.Anchored = false
local lower = part(model, "LowerArm", 1, 0, 0)
lower.Anchored = false
local hand = part(model, "Hand", 2, 0, 0)
hand.Anchored = false
local base = part(model, "Base", 0, 0, 0)
local shoulder = motor("Shoulder", upper, base, upper)
local elbow = motor("Elbow", lower, upper, lower, CFrame.new(1, 0, 0))
local wrist = motor("Wrist", hand, lower, hand, CFrame.new(1, 0, 0))
local tip = Instance.new("Attachment")
tip.Parent = hand
tip.CFrame = CFrame.new(0.25, 0, 0)
local humanoid = Instance.new("Humanoid")
humanoid.Parent = model
local animator = Instance.new("Animator")
animator.Parent = humanoid
local clip = Instance.new("Animation")
clip.AnimationId = "rbxassetid://0"
animator:LoadAnimation(clip)
local target = Instance.new("Attachment")
target.Parent = base
local ik = Instance.new("IKControl")
ik.Parent = humanoid
ik.Type = Enum.IKControlType.Position
ik.ChainRoot = upper
ik.EndEffector = tip
ik.Target = target
ik.SmoothTime = 0
local function solved()
    local mid = base.CFrame * shoulder.C0 * shoulder.Transform * shoulder.C1:Inverse() * elbow.C0 * elbow.Transform * elbow.C1:Inverse()
    local endPart = mid * wrist.C0 * wrist.Transform * wrist.C1:Inverse()
    return endPart * tip.CFrame
end
"#;

#[test]
fn an_ik_control_drives_animation_constraints_as_motors() {
    expect(
        &format!(
            r#"
        {RIG}
        local function arm(class, x)
            local model = Instance.new("Model")
            model.Parent = workspace
            local base = part(model, "Base", x, 0, 0)
            local lower = part(model, "Lower", x + 1, 0, 0)
            local hand = part(model, "Hand", x + 2, 0, 0)
            lower.Anchored, hand.Anchored = false, false
            local joints = {{}}
            for i, ends in {{ {{ base, lower }}, {{ lower, hand }} }} do
                local joint
                if class == "Motor6D" then
                    joint = motor("Joint" .. i, ends[1], ends[2])
                    joint.C0 = CFrame.new(1, 0, 0)
                else
                    local near, far = Instance.new("Attachment"), Instance.new("Attachment")
                    near.Position = Vector3.new(1, 0, 0)
                    near.Parent, far.Parent = ends[1], ends[2]
                    joint = Instance.new(class)
                    joint.IsKinematic = true
                    joint.Attachment0, joint.Attachment1 = near, far
                    joint.Parent = ends[2]
                end
                joints[i] = joint
            end
            local humanoid = Instance.new("Humanoid")
            humanoid.Parent = model
            local animator = Instance.new("Animator")
            animator.Parent = humanoid
            local clip = Instance.new("Animation")
            clip.AnimationId = "rbxassetid://0"
            animator:LoadAnimation(clip)
            local target = Instance.new("Attachment")
            target.Position = Vector3.new(1, 1, 0)
            target.Parent = base
            local ik = Instance.new("IKControl")
            ik.Type = Enum.IKControlType.Position
            ik.SmoothTime = 0
            ik.ChainRoot, ik.EndEffector, ik.Target = base, hand, target
            ik.Parent = humanoid
            local function solved()
                local at = base.CFrame
                for _, joint in joints do
                    at = at * joint.C0 * joint.Transform * joint.C1:Inverse()
                end
                return at.Position - base.Position
            end
            return ik, solved
        end
        for i, class in {{ "Motor6D", "AnimationConstraint" }} do
            local ik, solved = arm(class, i * 10)
            for _ = 1, 30 do task.wait() end
            print(class, ik:GetChainCount(), vec(solved()))
        end
        "#
        ),
        70,
        &[
            "Motor6D 1 1.000,1.000,0.000",
            "AnimationConstraint 1 1.000,1.000,0.000",
        ],
    );
}

#[test]
fn ik_control_solves_two_joint_chain_toward_target() {
    expect(
        &format!(
            r#"
        {SOLVED_RIG}
        target.CFrame = CFrame.new(1, 1, 0)
        for _ = 1, 30 do task.wait() end
        print("reach", cf(solved()), cf(elbow.Transform), cf(wrist.Transform))
        ik.Enabled = false
        task.wait()
        task.wait()
        print("disabled", cf(elbow.Transform), cf(wrist.Transform), cf(solved()))
        ik.Enabled = true
        ik.Weight = 0
        task.wait()
        task.wait()
        print("zero", cf(elbow.Transform), cf(wrist.Transform), cf(solved()))
        ik.Weight = 1
        target.CFrame = CFrame.new(1, 5, 0)
        for _ = 1, 30 do task.wait() end
        print("far", cf(solved()))
        tip.CFrame = CFrame.identity
        task.wait()
        task.wait()
        print("degenerate", cf(elbow.Transform), cf(wrist.Transform))
        "#
        ),
        80,
        &[
            "reach 1.000,1.000,0.000 0.000,0.000,0.000 0.000,0.000,0.000",
            "disabled 0.000,0.000,0.000 0.000,0.000,0.000 1.000,1.000,0.000",
            "zero 0.000,0.000,0.000 0.000,0.000,0.000 1.000,1.000,0.000",
            "far 0.441,2.206,0.000",
            "degenerate 0.000,0.000,0.000 0.000,0.000,0.000",
        ],
    );
}

#[test]
fn a_look_at_whose_ends_are_one_part_turns_the_joint_holding_it() {
    expect(
        &format!(
            r#"
        {SOLVED_RIG}
        ik.Type = Enum.IKControlType.LookAt
        ik.ChainRoot = upper
        ik.EndEffector = upper
        target.CFrame = CFrame.new(0, 1, -1)
        for _ = 1, 30 do task.wait() end
        print(ik:GetChainCount(), cf({{ Position = shoulder.Transform.LookVector }}))
        "#
        ),
        80,
        &["0 0.000,0.707,-0.707"],
    );
}

#[test]
fn a_chain_of_one_joint_is_given_the_whole_target_pose() {
    expect(
        &format!(
            r#"
        {RIG}
        for i, kind in {{ "Position", "Transform", "Rotation" }} do
            local model = Instance.new("Model")
            model.Parent = workspace
            local base = part(model, "Base", i * 20, 0, 0)
            local limb = part(model, "Limb", i * 20, 2, 0)
            limb.Anchored = false
            local joint = motor("Joint", base, limb)
            joint.C0, joint.C1 = CFrame.new(0, 1, 0), CFrame.new(0, -1, 0)
            local humanoid = Instance.new("Humanoid")
            humanoid.Parent = model
            local animator = Instance.new("Animator")
            animator.Parent = humanoid
            local target = Instance.new("Part")
            target.Anchored = true
            target.CFrame = CFrame.new(i * 20 + 2, 2, 0) * CFrame.Angles(0, 0, 0.5)
            target.Parent = model
            local ik = Instance.new("IKControl")
            ik.Type = Enum.IKControlType[kind]
            ik.SmoothTime = 0
            ik.ChainRoot, ik.EndEffector, ik.Target = base, limb, target
            ik.Parent = humanoid
            for _ = 1, 10 do task.wait() end
            local p = joint.Transform.Position
            local _, _, turn = joint.Transform:ToOrientation()
            print(kind, ik:GetChainCount(), string.format("%.2f,%.2f %.1f", p.X, p.Y, turn))
        end
        "#
        ),
        40,
        &[
            "Position 0 2.00,0.00 0.0",
            "Transform 0 2.48,0.12 0.5",
            "Rotation 0 0.48,0.12 0.5",
        ],
    );
}

const STACK: &str = r#"
    local function stack(count, kind, x)
        local model = Instance.new("Model")
        model.Parent = workspace
        local parts, joints = { part(model, "Base", x, 0, 0) }, {}
        for i = 1, count do
            parts[i + 1] = part(model, "Limb" .. i, x, 2 * i, 0)
            parts[i + 1].Anchored = false
            joints[i] = motor("Joint" .. i, parts[i], parts[i + 1])
            joints[i].C0, joints[i].C1 = CFrame.new(0, 1, 0), CFrame.new(0, -1, 0)
        end
        local humanoid = Instance.new("Humanoid")
        humanoid.Parent = model
        local animator = Instance.new("Animator")
        animator.Parent = humanoid
        local target = Instance.new("Part")
        target.Anchored = true
        target.CFrame = CFrame.new(x + 2, count + 1, 0) * CFrame.Angles(0, 0, 1)
        if count == 1 then
            target.CFrame = CFrame.new(x + 2, 2, 0) * CFrame.Angles(0, 0, 1)
        end
        target.Parent = model
        local ik = Instance.new("IKControl")
        ik.Type = Enum.IKControlType[kind]
        ik.SmoothTime = 0
        ik.ChainRoot, ik.EndEffector, ik.Target = parts[1], parts[count + 1], target
        local function read()
            local out = {}
            for i, joint in joints do
                local p = joint.Transform.Position
                local _, _, turn = joint.Transform:ToOrientation()
                local text = string.format("%.2f,%.2f/%.0f", p.X, p.Y, math.deg(turn))
                out[i] = string.gsub(text, "%-0%.00", "0.00")
            end
            return table.concat(out, " ")
        end
        return { ik = ik, humanoid = humanoid, animator = animator, joints = joints, read = read, last = parts[count + 1], x = x }
    end
"#;

#[test]
fn a_weight_moves_the_end_effector_that_share_of_the_way() {
    expect(
        &format!(
            r#"
        {RIG}{STACK}
        for _, count in {{ 1, 2 }} do
            local rig = stack(count, "Transform", count * 20)
            rig.ik.Weight = 0.5
            task.wait()
            rig.ik.Parent = rig.humanoid
            task.wait()
            local raw = rig.ik:GetRawFinalTarget().Position
            print(count, string.format("%.2f,%.2f", raw.X - rig.x, raw.Y))
            for _ = 1, 60 do task.wait() end
            if count == 1 then
                print(rig.read())
            end
        end
        "#
        ),
        200,
        &["1 1.48,1.12", "2.84,0.46/57", "2 1.48,2.62"],
    );
}

#[test]
fn a_rotation_control_keeps_the_end_of_a_longer_chain_where_it_was() {
    expect(
        &format!(
            r#"
        {RIG}{STACK}
        local rig = stack(2, "Rotation", 0)
        task.wait()
            rig.ik.Parent = rig.humanoid
            task.wait()
        print(rig.read())
        "#
        ),
        40,
        &["0.00,0.00/-19 0.00,0.00/76"],
    );
}

#[test]
fn a_control_drops_what_a_script_wrote_and_no_animation_gives() {
    expect(
        &format!(
            r#"
        {RIG}{STACK}
        for _, count in {{ 1, 2 }} do
            local rig = stack(count, "Position", count * 20)
            for _, joint in rig.joints do
                joint.Transform = CFrame.new(0.5, 0, 0) * CFrame.Angles(0, 0, 0.7)
            end
            rig.ik.Parent = rig.humanoid
            for _ = 1, 10 do task.wait() end
            local p = rig.last.Position
            local end_joint = rig.joints[count].Transform
            local _, _, turn = end_joint:ToOrientation()
            print(count, string.format("%.2f %.0f", end_joint.Position.Magnitude * (count - 1), math.deg(turn)))
            if count == 1 then
                print(rig.read())
            end
        end
        "#
        ),
        40,
        &["1 0.00 0", "2.00,0.00/0", "2 0.00 0"],
    );
}

#[test]
fn a_solve_turns_a_joint_where_its_translation_puts_it() {
    expect(
        &format!(
            r#"
        {RIG}{STACK}
        local rig = stack(2, "Position", 0)
        rig.joints[1].Transform = CFrame.new(0.5, 0, 0)
        rig.ik.Parent = rig.humanoid
        for _ = 1, 10 do task.wait() end
        local p = rig.joints[1].Transform.Position
        print(string.format("%.2f %.2f", p.X, p.Magnitude))
        "#
        ),
        40,
        &["0.50 0.50"],
    );
}

const STRAIGHT: &str = r#"
        local function chain(x, lengths)
            local model = Instance.new("Model")
            model.Parent = workspace
            local parts, joints = { part(model, "Base", x, 0, 0) }, {}
            for i = 1, 3 do
                parts[i + 1] = part(model, "Limb" .. i, x, 0, 0)
                parts[i + 1].Anchored = false
                joints[i] = motor("Joint" .. i, parts[i], parts[i + 1])
                joints[i].C0 = CFrame.new(0, i == 1 and 0.5 or lengths[i - 1] / 2, 0)
                joints[i].C1 = CFrame.new(0, -lengths[i] / 2, 0)
            end
            local humanoid = Instance.new("Humanoid")
            humanoid.Parent = model
            local animator = Instance.new("Animator")
            animator.Parent = humanoid
            local tip = Instance.new("Attachment")
            tip.Position = Vector3.new(0, lengths[3] / 2, 0)
            tip.Parent = parts[4]
            local target = Instance.new("Attachment")
            target.Parent = parts[1]
            local ik = Instance.new("IKControl")
            ik.Type = Enum.IKControlType.Position
            ik.SmoothTime = 0
            ik.ChainRoot, ik.EndEffector, ik.Target = parts[1], tip, target
            local function frames(distance, count)
                target.Position = Vector3.new(0, 0.5 + distance, 0)
                local out = {}
                for i = 1, count do
                    task.wait()
                    local at = parts[1].CFrame
                    local slid = 0
                    for _, joint in joints do
                        at = at * joint.C0 * joint.Transform * joint.C1:Inverse()
                        slid += joint.Transform.Position.Magnitude
                    end
                    local reached = (at * tip.CFrame).Position.Y - parts[1].Position.Y - 0.5
                    out[i] = string.format("%.0f/%.0f", reached, slid)
                end
                return table.concat(out, " ")
            end
            return ik, humanoid, frames, joints
        end
"#;

#[test]
fn a_straight_three_joint_position_chain_folds_and_keeps_its_fold_as_studio_does() {
    expect(
        &format!(
            r#"
        {RIG}{STRAIGHT}
        for i, case in {{ {{ {{ 5, 2, 3 }}, 3 }}, {{ {{ 2, 4, 6 }}, 8 }}, {{ {{ 3, 5, 2 }}, 3 }} }} do
            local ik, humanoid, frames, joints = chain(i * 30, case[1])
            ik.Parent = humanoid
            print(frames(case[2], 4))
            if i == 2 then
                ik.Enabled = false
                joints[2].C1 = CFrame.new(0, -1.5, 0)
                joints[3].C0 = CFrame.new(0, 1.5, 0)
                task.wait()
                ik.Enabled = true
                print(frames(8, 2))
            end
            if i == 3 then
                print(frames(4, 2))
                for _, property in {{ "Enabled", "Parent", "ChainRoot", "EndEffector", "Target" }} do
                    local value = ik[property]
                    if property == "Enabled" then
                        ik.Enabled = false
                    else
                        ik[property] = nil
                    end
                    task.wait()
                    ik[property] = value
                    print(frames(4, 2))
                end
            end
            ik:Destroy()
        end
        "#
        ),
        60,
        &[
            "0/0 10/0 0/0 10/0",
            "8/4 8/4 8/4 8/4",
            "8/3 8/3",
            "-4/0 7/3 4/0 4/0",
            "4/0 4/0",
            "4/0 4/0",
            "4/0 4/0",
            "4/0 4/0",
            "4/0 4/0",
            "4/0 4/0",
        ],
    );
}

#[test]
fn a_straight_chain_keeps_the_lengths_it_was_bound_with_until_bound_anew() {
    expect(
        &format!(
            r#"
        {RIG}{STRAIGHT}
        for i, property in {{ "Enabled", "Parent", "ChainRoot", "EndEffector", "Target" }} do
            local ik, humanoid, frames, joints = chain(i * 30, {{ 2, 4, 6 }})
            ik.Parent = humanoid
            frames(10, 2)
            joints[2].C0 = CFrame.new(0, 0, 0)
            local held = frames(6, 3)
            ik.Weight = 0
            held = held .. " " .. frames(6, 2)
            ik.Weight = 1
            held = held .. " " .. frames(6, 2)
            local value = ik[property]
            if property == "Enabled" then
                ik.Enabled = false
            else
                ik[property] = nil
            end
            task.wait()
            ik[property] = value
            print(held, frames(6, 2))
            ik:Destroy()
        end
        local ik, humanoid, frames, joints = chain(200, {{ 2, 4, 6 }})
        ik.Parent = humanoid
        frames(8, 2)
        joints[2].C1 = CFrame.new(0, -0.5, 0)
        print(frames(9, 2), frames(7.5, 2))
        "#
        ),
        120,
        &[
            "8/1 8/1 8/1 8/1 8/1 8/1 8/1 9/0 9/0",
            "8/1 8/1 8/1 8/1 8/1 8/1 8/1 9/0 9/0",
            "8/1 8/1 8/1 8/1 8/1 8/1 8/1 9/0 9/0",
            "8/1 8/1 8/1 8/1 8/1 8/1 8/1 9/0 9/0",
            "8/1 8/1 8/1 8/1 8/1 8/1 8/1 9/0 9/0",
            "8/2 8/2 8/2 8/2",
        ],
    );
}

#[test]
fn a_straight_chain_a_track_poses_is_folded_from_the_pose_at_every_step() {
    expect(
        &format!(
            r#"
        {RIG}{STRAIGHT}
        local function play(joints, pose)
            local made = Instance.new("KeyframeSequence")
            made.Loop = true
            for _, time in {{ 0, 1 }} do
                local key = Instance.new("Keyframe")
                key.Time = time
                local parent = Instance.new("Pose")
                parent.Name, parent.Weight = "Base", 0
                parent.Parent = key
                for i = 1, 2 do
                    local limb = Instance.new("Pose")
                    limb.Name = "Limb" .. i
                    if i == 2 then
                        limb.CFrame = pose
                    else
                        limb.Weight = 0
                    end
                    limb.Parent = parent
                    parent = limb
                end
                key.Parent = made
            end
            local animation = Instance.new("Animation")
            animation.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(made)
            local animator = joints[1].Part0.Parent.Humanoid.Animator
            local track = animator:LoadAnimation(animation)
            track:Play(0)
            for _ = 1, 4 do task.wait() end
            return track
        end
        for i, case in {{
            {{ {{ 3, 5, 2 }}, CFrame.Angles(0, 0, math.pi), 3, 4 }},
            {{ {{ 5, 2, 3 }}, CFrame.new(0, 1, 0), 3, 3 }},
        }} do
            local ik, humanoid, frames, joints = chain(i * 30, case[1])
            local track = play(joints, case[2])
            ik.Parent = humanoid
            local posed = frames(case[3], 3)
            local moved = frames(case[4], 2)
            track:Stop(0)
            print(posed, "|", moved, "|", frames(case[4], 4))
        end
        "#
        ),
        80,
        &[
            "7/3 7/3 7/3 | 10/0 10/0 | -4/0 10/0 -4/0 10/0",
            "0/0 0/0 0/0 | 0/0 0/0 | 10/0 0/0 10/0 0/0",
        ],
    );
}

#[test]
fn a_bent_chain_takes_ten_passes_a_step_under_a_track_and_after_it() {
    expect(
        &format!(
            r#"
        {RIG}{STRAIGHT}
        local ik, humanoid, frames, joints = chain(30, {{ 3, 5, 2 }})
        local made = Instance.new("KeyframeSequence")
        made.Loop = true
        for _, time in {{ 0, 1 }} do
            local key = Instance.new("Keyframe")
            key.Time = time
            local base, first, second = Instance.new("Pose"), Instance.new("Pose"), Instance.new("Pose")
            base.Name, base.Weight = "Base", 0
            first.Name, first.Weight = "Limb1", 0
            second.Name, second.CFrame = "Limb2", CFrame.Angles(0, 0, math.rad(30))
            second.Parent, first.Parent, base.Parent = first, base, key
            key.Parent = made
        end
        local animation = Instance.new("Animation")
        animation.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(made)
        local track = humanoid.Animator:LoadAnimation(animation)
        track:Play(0)
        for _ = 1, 4 do task.wait() end
        ik.Parent = humanoid
        local base = joints[1].Part0
        local function tips(distance, expected)
            frames(distance, 0)
            local near = {{}}
            for i, studio in expected do
                task.wait()
                local at = base.CFrame
                for _, joint in joints do
                    at = at * joint.C0 * joint.Transform * joint.C1:Inverse()
                end
                local tip = (at * CFrame.new(0, 1, 0)).Position - base.Position - Vector3.new(0, 0.5, 0)
                near[i] = (tip - Vector3.new(studio[1], studio[2], 0)).Magnitude < 0.02
                    and "studio" or string.format("%.2f,%.2f", tip.X, tip.Y)
            end
            print(table.concat(near, " "))
        end
        tips(3, {{ {{ 3.63, 2.16 }}, {{ 3.63, 2.16 }} }})
        tips(4, {{ {{ 2.78, 3.51 }}, {{ 2.78, 3.51 }} }})
        track:Stop(0)
        tips(4, {{ {{ -1.45, 4.85 }}, {{ 0.39, 4.13 }}, {{ -0.29, 4.16 }}, {{ 0.07, 4.08 }} }})
        "#
        ),
        80,
        &[
            "studio studio",
            "studio studio",
            "studio studio studio studio",
        ],
    );
}

#[test]
fn a_bent_chain_twists_its_second_joint_along_the_way_of_the_passes() {
    expect(
        &format!(
            r#"
        {RIG}{STRAIGHT}
        local ik, humanoid, frames, joints = chain(30, {{ 3, 5, 2 }})
        local made = Instance.new("KeyframeSequence")
        made.Loop = true
        for _, time in {{ 0, 1 }} do
            local key = Instance.new("Keyframe")
            key.Time = time
            local base, first, second = Instance.new("Pose"), Instance.new("Pose"), Instance.new("Pose")
            base.Name, base.Weight = "Base", 0
            first.Name, first.Weight = "Limb1", 0
            second.Name, second.CFrame = "Limb2", CFrame.Angles(math.rad(30), 0, 0)
            second.Parent, first.Parent, base.Parent = first, base, key
            key.Parent = made
        end
        local animation = Instance.new("Animation")
        animation.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(made)
        humanoid.Animator:LoadAnimation(animation):Play(0)
        for _ = 1, 4 do task.wait() end
        ik.Target.Position = Vector3.new(8, 8.5, 8)
        ik.Parent = humanoid
        task.wait()
        task.wait()
        local turned = joints[2].Transform
        local right = turned.RightVector
        print((string.gsub(string.format("%.2f %.2f %.2f", right.X, right.Y, right.Z), "%-0%.00", "0.00")))
        "#
        ),
        40,
        &["0.97 0.00 -0.26"],
    );
}

#[test]
fn a_bent_transform_chain_takes_the_passes_at_any_weight_and_after_its_target_moves() {
    expect(
        &format!(
            r#"
        {RIG}{STRAIGHT}
        local ik, humanoid, _, joints = chain(30, {{ 2, 2, 1 }})
        ik.Type, ik.Weight = Enum.IKControlType.Transform, 0.5
        ik.Target.CFrame = CFrame.new(3, 3.5, 0) * CFrame.Angles(0, 0, 1)
        ik.Parent = humanoid
        local function frames(expected)
            local near = {{}}
            for i, studio in expected do
                task.wait()
                local off = {{}}
                for j = 1, 2 do
                    local _, _, turn = joints[j].Transform:ToOrientation()
                    if math.abs(math.deg(turn) - studio[j]) > 0.5 then
                        table.insert(off, string.format("%.2f", math.deg(turn)))
                    end
                end
                near[i] = #off == 0 and "studio" or table.concat(off, ",")
            end
            print(table.concat(near, " "))
        end
        frames({{ {{ -9.9, -44.93 }}, {{ -39.33, -14.38 }}, {{ -51.37, -2 }}, {{ -54.79, -0.51 }} }})
        task.wait()
        task.wait()
        ik.Target.CFrame = CFrame.new(-3, 3.5, 0)
        frames({{ {{ -66.57, 119.92 }}, {{ -18.13, 106.28 }}, {{ 5.38, 85.08 }} }})
        "#
        ),
        40,
        &["studio studio studio studio", "studio studio studio"],
    );
}
