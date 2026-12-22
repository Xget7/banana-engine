use crate::tests::*;

const ARM: &str = r#"
local RunService = game:GetService("RunService")
local V = Vector3.new
local model = Instance.new("Model")
local parts, joints = {}, {}
local function part(name, y)
    local p = Instance.new("Part")
    p.Name, p.Size, p.CanCollide, p.CFrame = name, Vector3.one, false, CFrame.new(0, 100 + y, 0)
    p.Parent = model
    parts[name] = p
end
part("Root", 0)
part("Upper", -1)
part("Lower", -3)
part("Hand", -4.5)
parts.Root.Anchored = true
local function joint(name, part0, part1, c0, c1)
    local j = Instance.new("Motor6D")
    j.Name, j.Part0, j.Part1 = name, parts[part0], parts[part1]
    j.C0, j.C1 = CFrame.new(0, c0, 0), CFrame.new(0, c1, 0)
    j.Parent = parts[part1]
    joints[name] = j
end
joint("Shoulder", "Root", "Upper", 0, 1)
joint("Elbow", "Upper", "Lower", -1, 1)
joint("Wrist", "Lower", "Hand", -1, 0.5)
local controller = Instance.new("AnimationController", model)
local animator = Instance.new("Animator", controller)
model.Parent = workspace
local target = Instance.new("Part")
target.Anchored, target.CanCollide, target.CFrame = true, false, CFrame.new(0, 98, -1.7)
target.Parent = workspace
local function control(priority, weight)
    local ik = Instance.new("IKControl")
    ik.Type, ik.SmoothTime = Enum.IKControlType.Position, 0
    ik.ChainRoot, ik.EndEffector, ik.Target = parts.Upper, parts.Hand, target
    ik.Priority, ik.Weight = priority, weight
    ik.Parent = controller
    return ik
end
local function frames(n)
    for _ = 1, n do RunService.Heartbeat:Wait() end
end
local function at(cf)
    local p = cf.Position - V(0, 100, 0)
    local function r(x) return string.format("%.1f", math.round(x * 10) / 10 + 0) end
    return r(p.X) .. "," .. r(p.Y) .. "," .. r(p.Z)
end
local function bend(degrees)
    local sequence = Instance.new("KeyframeSequence")
    sequence.Loop = true
    for _, time in { 0, 1 } do
        local key = Instance.new("Keyframe")
        key.Time = time
        local parent = key
        for _, name in { "Root", "Upper", "Lower", "Hand" } do
            local pose = Instance.new("Pose")
            pose.Name = name
            if name == "Lower" then pose.CFrame = CFrame.Angles(math.rad(degrees), 0, 0) end
            pose.Parent = parent
            parent = pose
        end
        key.Parent = sequence
    end
    local animation = Instance.new("Animation")
    animation.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(sequence)
    animator:LoadAnimation(animation):Play(0)
end
"#;

fn arm(body: &str) -> Vec<String> {
    let mut server = Server::new(&Options::default()).unwrap();
    server
        .run_extra_script(&format!("{ARM}\n{body}\nprint(\"done\")"))
        .unwrap();
    step_until(&mut server, |out| {
        out.iter()
            .any(|line| line == "done" || line.contains("Script"))
    })
}

#[test]
fn a_control_blends_from_the_animated_pose_and_not_from_the_one_it_solved() {
    let out = arm(r#"
        bend(90)
        frames(8)
        print("animated", at(parts.Hand.CFrame))
        local ik = control(0, 1)
        for _, weight in { 1, 0.5, 0, 1, 0 } do
            ik.Weight = weight
            frames(20)
            print(weight, at(parts.Hand.CFrame), at(ik:GetRawFinalTarget()))
        end
        ik.Enabled = false
        frames(8)
        print("disabled", at(parts.Hand.CFrame))
        "#);
    assert_eq!(
        out,
        [
            "animated 0.0,-2.0,-2.5",
            "1 0.0,-2.0,-1.7 0.0,-2.0,-1.7",
            "0.5 0.0,-2.0,-2.1 0.0,-2.0,-2.1",
            "0 0.0,-2.0,-2.5 0.0,-2.0,-2.5",
            "1 0.0,-2.0,-1.7 0.0,-2.0,-1.7",
            "0 0.0,-2.0,-2.5 0.0,-2.0,-2.5",
            "disabled 0.0,-2.0,-2.5",
            "done",
        ]
    );
}

#[test]
fn a_control_with_no_weight_leaves_what_a_lower_priority_one_solved() {
    let out = arm(r#"
        bend(90)
        local low, high = control(0, 1), control(1, 0)
        frames(20)
        print(at(parts.Hand.CFrame), at(low:GetRawFinalTarget()), at(high:GetRawFinalTarget()))
        "#);
    assert_eq!(out, ["0.0,-2.0,-1.7 0.0,-2.0,-1.7 0.0,-2.0,-1.7", "done"]);
}

#[test]
fn a_chain_from_the_hand_to_the_arm_keeps_its_animated_pose_at_no_weight() {
    let out = arm(r#"
        bend(90)
        frames(8)
        local ik = control(0, 0)
        ik.ChainRoot, ik.EndEffector = parts.Hand, parts.Upper
        frames(20)
        print(at(parts.Hand.CFrame), at(parts.Upper.CFrame))
        "#);
    assert_eq!(out, ["0.0,-2.0,-2.5 0.0,-1.0,0.0", "done"]);
}

#[test]
fn a_control_with_no_weight_and_no_track_rests() {
    let out = arm(r#"
        bend(90)
        local ik = control(0, 1)
        frames(20)
        for _, track in animator:GetPlayingAnimationTracks() do track:Stop(0) end
        ik.Weight = 0
        frames(20)
        print(at(parts.Hand.CFrame))
        "#);
    assert_eq!(out, ["0.0,-4.5,0.0", "done"]);
}
