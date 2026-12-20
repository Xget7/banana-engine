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
            "badWorld false invalid argument #1 to 'GetNodeWorldCFrame' (number expected, got table)",
            "badLocal false invalid argument #1 to 'GetNodeLocalCFrame' (number expected, got string)",
            "nilIndex false Argument 1 missing or nil",
            "floatIndex true",
            "repeat 0 0 true",
            "solve false The current thread cannot call 'Solve' (lacking capability RobloxScript)",
        ],
    );
}

#[test]
fn ik_control_chain_target_and_smoothing_queries() {
    expect(
        &format!(
            r#"
        {RIG}
        local model = Instance.new("Model")
        model.Parent = workspace
        local upper = part(model, "LeftUpperArm", 0, 2, 0)
        local lower = part(model, "LeftLowerArm", 0, 1, 0)
        local hand = part(model, "LeftHand", 0, 0, 0)
        motor("LeftElbow", upper, lower)
        local wrist = motor("LeftWrist", lower, hand)
        local humanoid = Instance.new("Humanoid")
        humanoid.Parent = model
        local ik = Instance.new("IKControl")
        ik.Parent = humanoid
        print("defaults", ik.Type == Enum.IKControlType.Transform, ik.Weight, ik.SmoothTime, ik.Enabled, ik.Priority)
        print("offsets", ik.Offset == CFrame.identity, ik.EndEffectorOffset == CFrame.identity)
        print("empty", ik:GetChainCount(), ik:GetChainLength(), cf(ik:GetNodeWorldCFrame(1)), cf(ik:GetRawFinalTarget()))
        ik.ChainRoot = upper
        ik.EndEffector = hand
        print("chain", ik:GetChainCount(), ik:GetChainLength())
        for i = 1, 4 do print("world", i, cf(ik:GetNodeWorldCFrame(i))) end
        for i = 1, 4 do print("local", i, cf(ik:GetNodeLocalCFrame(i))) end
        print("range", cf(ik:GetNodeWorldCFrame(0)), cf(ik:GetNodeWorldCFrame(5)), cf(ik:GetNodeWorldCFrame(-1)))
        print("badIndex", pcall(function() return ik:GetNodeWorldCFrame("1") end))
        print("missingIndex", pcall(function() return ik:GetNodeWorldCFrame() end))
        local target = Instance.new("Attachment")
        target.Parent = hand
        target.CFrame = CFrame.new(10, 0, 0)
        ik.Target = target
        ik.SmoothTime = 0
        print("raw", cf(ik:GetRawFinalTarget()), cf(ik:GetSmoothedFinalTarget()))
        ik.Weight = 0.5
        print("half", cf(ik:GetRawFinalTarget()))
        ik.Weight = 0
        print("none", cf(ik:GetRawFinalTarget()))
        ik.Weight = 2
        print("clamped", cf(ik:GetRawFinalTarget()))
        ik.Weight = 1
        ik.Offset = CFrame.new(0, 1, 0)
        print("offset", cf(ik:GetRawFinalTarget()))
        ik.EndEffectorOffset = CFrame.new(0, 0, 2)
        print("effectorOffset", cf(ik:GetRawFinalTarget()))
        ik.Offset = CFrame.identity
        ik.EndEffectorOffset = CFrame.identity
        ik.Type = Enum.IKControlType.LookAt
        print("lookAt", cf(ik:GetRawFinalTarget()), vec(ik:GetRawFinalTarget().LookVector))
        ik.Type = Enum.IKControlType.Transform
        target.CFrame = CFrame.new(0, 0, 0)
        ik.SmoothTime = 0.1
        print("smoothFirst", cf(ik:GetSmoothedFinalTarget()))
        target.CFrame = CFrame.new(100, 0, 0)
        print("smoothSameFrame", cf(ik:GetSmoothedFinalTarget()))
        task.wait()
        print("smoothOneFrame", cf(ik:GetSmoothedFinalTarget()))
        task.wait(2)
        print("smoothSettled", cf(ik:GetSmoothedFinalTarget()))
        ik.EndEffector = wrist
        ik.ChainRoot = upper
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
        200,
        &[
            "defaults true 1 0.05000000074505806 true 0",
            "offsets true true",
            "empty 0 0 0.000,0.000,0.000 0.000,0.000,0.000",
            "chain 2 2",
            "world 1 0.000,2.000,0.000",
            "world 2 0.000,1.000,0.000",
            "world 3 0.000,0.000,0.000",
            "world 4 0.000,0.000,0.000",
            "local 1 0.000,0.000,0.000",
            "local 2 0.000,-1.000,0.000",
            "local 3 0.000,-1.000,0.000",
            "local 4 0.000,0.000,0.000",
            "range 0.000,0.000,0.000 0.000,0.000,0.000 0.000,0.000,0.000",
            "badIndex true 0, 2, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "missingIndex false Argument 1 missing or nil",
            "raw 10.000,0.000,0.000 10.000,0.000,0.000",
            "half 5.000,0.000,0.000",
            "none 0.000,0.000,0.000",
            "clamped 10.000,0.000,0.000",
            "offset 10.000,1.000,0.000",
            "effectorOffset 10.000,1.000,2.000",
            "lookAt 10.000,0.000,0.000 1.000,0.000,0.000",
            "smoothFirst 10.000,0.000,0.000",
            "smoothSameFrame 10.000,0.000,0.000",
            "smoothOneFrame 14.016,0.000,0.000",
            "smoothSettled 100.000,0.000,0.000",
            "jointEnd 2 2 0.000,0.000,0.000",
            "attachmentRoot 2 2 0.000,2.000,0.000",
            "short 1 1",
            "bad 0 0 0.000,0.000,0.000",
            "destroyedRoot 0 0 0.000,0.000,0.000",
        ],
    );
}

const SOLVED_RIG: &str = r#"
local function cf(c) return string.format("%.3f,%.3f,%.3f", c.Position.X, c.Position.Y, c.Position.Z) end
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
local lower = part(model, "LowerArm", 1, 0, 0)
local hand = part(model, "Hand", 2, 0, 0)
local elbow = motor("Elbow", lower, upper, lower, CFrame.new(1, 0, 0))
local wrist = motor("Wrist", hand, lower, hand, CFrame.new(1, 0, 0))
local tip = Instance.new("Attachment")
tip.Parent = hand
tip.CFrame = CFrame.new(1, 0, 0)
local humanoid = Instance.new("Humanoid")
humanoid.Parent = model
local animator = Instance.new("Animator")
animator.Parent = humanoid
animator:LoadAnimation(Instance.new("Animation"))
local target = Instance.new("Attachment")
target.Parent = upper
local ik = Instance.new("IKControl")
ik.Parent = humanoid
ik.Type = Enum.IKControlType.Position
ik.ChainRoot = upper
ik.EndEffector = tip
ik.Target = target
ik.SmoothTime = 0
local function solved()
    local mid = upper.CFrame * elbow.C0 * elbow.Transform * elbow.C1:Inverse()
    local endPart = mid * wrist.C0 * wrist.Transform * wrist.C1:Inverse()
    return endPart * tip.CFrame
end
"#;

#[test]
fn ik_control_solves_two_joint_chain_toward_target() {
    expect(
        &format!(
            r#"
        {SOLVED_RIG}
        target.CFrame = CFrame.new(1, 1, 0)
        task.wait()
        task.wait()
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
        task.wait()
        task.wait()
        print("far", cf(solved()))
        tip.CFrame = CFrame.identity
        task.wait()
        task.wait()
        print("degenerate", cf(elbow.Transform), cf(wrist.Transform))
        "#
        ),
        20,
        &[
            "reach 1.000,1.000,0.000 0.000,0.000,0.000 0.000,0.000,0.000",
            "disabled 0.000,0.000,0.000 0.000,0.000,0.000 3.000,0.000,0.000",
            "zero 0.000,0.000,0.000 0.000,0.000,0.000 3.000,0.000,0.000",
            "far 1.000,2.000,0.000",
            "degenerate 0.000,0.000,0.000 0.000,0.000,0.000",
        ],
    );
}
