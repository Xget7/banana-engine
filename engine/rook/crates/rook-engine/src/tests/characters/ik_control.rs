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
            "1 0.0,-2.0,-1.7 0.0,-2.0,-1.2",
            "0.5 0.0,-2.0,-2.1 0.0,-2.0,-1.6",
            "0 0.0,-2.0,-2.5 0.0,-2.0,-2.0",
            "1 0.0,-2.0,-1.7 0.0,-2.0,-1.2",
            "0 0.0,-2.0,-2.5 0.0,-2.0,-2.0",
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
    assert_eq!(out, ["0.0,-2.0,-1.7 0.0,-2.0,-1.2 0.0,-2.0,-1.2", "done"]);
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
fn a_control_that_lets_go_leaves_the_joints_where_it_put_them() {
    for release in [
        "ik.Weight = 0",
        "ik.Enabled = false",
        "ik.Target = nil",
        "ik.EndEffector = nil",
        "ik.Parent = workspace",
        "ik:Destroy()",
    ] {
        let out = arm(&format!(
            r#"
            local ik = control(0, 1)
            frames(20)
            local solved = at(parts.Hand.CFrame)
            {release}
            frames(20)
            print(solved ~= "0.0,-4.5,0.0", at(parts.Hand.CFrame) == solved)
            "#
        ));
        assert_eq!(out, ["true true", "done"], "{release}");
    }
}

#[test]
fn a_control_anywhere_under_the_rig_is_solved() {
    for holder in ["controller", "model", "parts.Root"] {
        let out = arm(&format!(
            r#"
            local ik = control(0, 1)
            ik.Parent = {holder}
            frames(20)
            print(at(parts.Hand.CFrame) ~= "0.0,-4.5,0.0")
            "#
        ));
        assert_eq!(out, ["true", "done"], "{holder}");
    }
}

#[test]
fn a_playing_track_takes_back_the_joints_it_does_not_pose() {
    let out = arm(r#"
        local sequence = Instance.new("KeyframeSequence")
        sequence.Loop = true
        for _, time in { 0, 1 } do
            local key = Instance.new("Keyframe")
            key.Time = time
            local root, upper = Instance.new("Pose"), Instance.new("Pose")
            root.Name, upper.Name = "Root", "Upper"
            upper.Parent, root.Parent, key.Parent = root, key, sequence
        end
        local animation = Instance.new("Animation")
        animation.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(sequence)
        local turned = CFrame.Angles(1, 0, 0)
        local function write() joints.Elbow.Transform = turned frames(3) print(math.abs(joints.Elbow.Transform:ToEulerAnglesXYZ() - 1) < 0.01) end
        write()
        local track = animator:LoadAnimation(animation)
        track:Play(0)
        write()
        track:AdjustWeight(0, 0)
        frames(3)
        write()
        track:Stop(0)
        frames(3)
        write()
        "#);
    assert_eq!(out, ["true", "false", "true", "true", "done"]);
}

#[test]
fn a_rotation_control_passes_once_over_a_straight_chain_of_three() {
    let out = arm(r#"
        for _, weight in { 0.1, 1 } do
            local rig = Instance.new("Model")
            local links, motors = {}, {}
            for i = 0, 3 do
                local p = Instance.new("Part")
                p.Anchored, p.CanCollide, p.Position = i == 0, false, V(20, 50 + 2 * i, 0)
                p.Parent = rig
                links[i + 1] = p
            end
            for i = 1, 3 do
                local j = Instance.new("Motor6D")
                j.C0, j.C1 = CFrame.new(0, 1, 0), CFrame.new(0, -1, 0)
                j.Part0, j.Part1, j.Parent = links[i], links[i + 1], links[i + 1]
                motors[i] = j
            end
            local holder = Instance.new("AnimationController", rig)
            Instance.new("Animator", holder)
            rig.Parent = workspace
            local goal = Instance.new("Part")
            goal.Anchored, goal.CanCollide = true, false
            goal.CFrame, goal.Parent = CFrame.new(23, 54, 0) * CFrame.Angles(0, 0, 1), rig
            local tip = Instance.new("Attachment", links[4])
            local ik = Instance.new("IKControl")
            ik.Type, ik.SmoothTime, ik.Weight = Enum.IKControlType.Rotation, 0, weight
            ik.ChainRoot, ik.EndEffector, ik.Target, ik.Parent = links[1], tip, goal, holder
            frames(20)
            local turned = {}
            for i, j in motors do
                local _, _, z = j.Transform:ToOrientation()
                turned[i] = math.round(math.deg(z))
            end
            print(table.concat(turned, " "))
            rig:Destroy()
        end
        "#);
    assert_eq!(out, ["-3 -14 67", "-4 -11 73", "done"]);
}

fn solving(body: &str) -> Vec<String> {
    arm(&format!(
        r#"
        local function round(x)
            local r = math.round(x * 10) / 10
            return tostring(r == 0 and 0 or r)
        end
        local function vec(v) return round(v.X) .. "," .. round(v.Y) .. "," .. round(v.Z) end
        local function here(cf)
            return if cf == CFrame.identity then "identity" else vec(cf.Position - V(0, 100, 0))
        end
        local function put(x, y, z, turn)
            target.CFrame = CFrame.new(x, 100 + y, z) * CFrame.Angles(0, math.rad(turn or 0), 0)
        end
        local ik
        local function show(label)
            local raw, smooth = ik:GetRawFinalTarget(), ik:GetSmoothedFinalTarget()
            print(label, here(raw), vec(raw.LookVector), raw == smooth)
            print("hand", here(parts.Hand.CFrame), vec(parts.Hand.CFrame.LookVector),
                here(parts.Lower.CFrame * CFrame.new(0, 1, 0)))
        end
        {body}
        "#
    ))
}

#[test]
fn a_control_aims_the_wrist_and_counts_the_joint_that_holds_its_root() {
    let out = solving(
        r#"
        bend(0)
        frames(5)
        put(0, -2, -2, 90)
        ik = control(0, 1)
        print("same frame", here(ik:GetRawFinalTarget()), ik:GetChainCount())
        frames(8)
        show("position")
        print("chain", ik:GetChainCount(), round(ik:GetChainLength()))
        for i = 1, 4 do
            print("node", here(ik:GetNodeWorldCFrame(i)), vec(ik:GetNodeLocalCFrame(i).Position))
        end
        ik.Type = Enum.IKControlType.Transform
        frames(8)
        show("transform")
        ik.Type = Enum.IKControlType.Rotation
        frames(8)
        show("rotation")
        ik.Type = Enum.IKControlType.LookAt
        frames(8)
        print("look at", here(ik:GetRawFinalTarget()), vec(ik:GetRawFinalTarget().LookVector))
        ik.Type = Enum.IKControlType.Transform
        put(0, -8, 0)
        frames(8)
        show("too far")
        put(0, -2, -2)
        ik.Offset = CFrame.new(0, 0, -0.5)
        frames(8)
        show("offset")
        ik.Offset = CFrame.identity
        ik.EndEffectorOffset = CFrame.new(0, 0.5, 0)
        frames(8)
        show("effector offset")
        ik.EndEffectorOffset = CFrame.identity
        local pole = Instance.new("Attachment")
        pole.CFrame = CFrame.new(10, -1, -1)
        pole.Parent = parts.Root
        ik.Pole = pole
        frames(8)
        show("pole")
        ik.Pole = nil
        ik.Weight = 0.5
        frames(8)
        show("half")
        ik.Weight = 0
        frames(8)
        show("none")
        ik.Weight = 1
        ik.Enabled = false
        frames(8)
        show("disabled")
        "#,
    );
    assert_eq!(
        out,
        [
            "same frame identity 2",
            "position 0,-1.5,-2 0,0,-1 true",
            "hand 0,-1.4,-2.5 0,1,0.2 0,-2,-0.1",
            "chain 2 4",
            "node 0,0,0 0,100,0",
            "node 0,-2,-0.1 0,-2,0",
            "node 0,-1.5,-2 0,-2,0",
            "node identity 0,0,0",
            "transform 0,-1.5,-2 -1,0,0 true",
            "hand 0,-2,-2 -1,0,0 0,-2,-0.1",
            "rotation 0,-4,0 -1,0,0 true",
            "hand 0,-4.5,0 -1,0,0 0,-2,0",
            "look at 0,-2,-2 0,0,-1",
            "too far 0,-7.5,0 0,0,-1 true",
            "hand 0,-4.5,0 0,0,-1 0,-2,0",
            "offset 0,-1.5,-2.5 0,0,-1 true",
            "hand 0,-2,-2.5 0,0,-1 0,-1.9,-0.5",
            "effector offset 0,-2,-2 0,0,-1 true",
            "hand 0,-2.5,-2 0,0,-1 0,-2,0",
            "pole 0,-1.5,-2 0,0,-1 true",
            "hand 0,-2,-2 0,0,-1 1.6,-0.8,-1",
            "half 0,-2.8,-1 0,0,-1 true",
            "hand 0,-3.3,-1 0,0,-1 0,-1.8,0.8",
            "none 0,-4,0 0,0,-1 true",
            "hand 0,-4.5,0 0,0,-1 0,-2,0",
            "disabled 0,-4,0 0,0,-1 true",
            "hand 0,-4.5,0 0,0,-1 0,-2,0",
            "done",
        ]
    );
}

#[test]
fn a_control_with_no_track_keeps_solving_from_its_last_pose() {
    let out = solving(
        r#"
        put(0, -2, -2, 90)
        ik = control(0, 1)
        frames(8)
        show("position")
        "#,
    );
    assert_eq!(
        out,
        [
            "position 0,-2,-1.5 0,1,0 true",
            "hand 0,-2,-2 0,1,0 0,-1.9,0.5",
            "done",
        ]
    );
}

#[test]
fn a_smoothed_target_settles_where_the_end_effector_goes() {
    let out = solving(
        r#"
        bend(0)
        put(0, -2, -2)
        ik = control(0, 1)
        ik.SmoothTime = 0.1
        frames(60)
        print(here(ik:GetRawFinalTarget()), here(ik:GetSmoothedFinalTarget()))
        ik.SmoothTime = 0
        frames(3)
        print(here(ik:GetRawFinalTarget()), here(ik:GetSmoothedFinalTarget()))
        "#,
    );
    assert_eq!(out, ["0,-1.5,-2 0,-2,-2", "0,-1.5,-2 0,-1.5,-2", "done"]);
}

#[test]
fn a_look_at_chain_shares_the_turn_from_its_root() {
    let out = arm(r#"
        for _, child in model:GetChildren() do
            if child:IsA("BasePart") or child:IsA("AnimationController") then child:Destroy() end
        end
        model:Destroy()
        local RunService = game:GetService("RunService")
        local function chain(count, at, weight, length, about)
            length = length or 1
            local body = Instance.new("Model")
            local parts, motors = {}, {}
            for i = 1, count do
                local p = Instance.new("Part")
                p.Name, p.Size, p.CanCollide, p.CFrame = "P" .. i, Vector3.one, false, CFrame.new(0, 800 - length * (i - 1), 0)
                p.Anchored = i == 1
                p.Parent = body
                parts[i] = p
                if i > 1 then
                    local m = Instance.new("Motor6D")
                    m.Part0, m.Part1 = parts[i - 1], p
                    m.C0, m.C1 = CFrame.new(0, -length / 2, 0), CFrame.new(0, length / 2, 0)
                    m.Parent = p
                    motors[i - 1] = m
                end
            end
            local holder = Instance.new("AnimationController", body)
            local animator = Instance.new("Animator", holder)
            body.Parent = workspace
            local sequence = Instance.new("KeyframeSequence")
            sequence.Loop = true
            for _, time in { 0, 1 } do
                local key = Instance.new("Keyframe")
                key.Time = time
                local parent = key
                for i = 1, count do
                    local pose = Instance.new("Pose")
                    pose.Name, pose.Parent = "P" .. i, parent
                    parent = pose
                end
                key.Parent = sequence
            end
            local animation = Instance.new("Animation")
            animation.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(sequence)
            animator:LoadAnimation(animation):Play(0)
            local aim = Instance.new("Part")
            aim.Anchored, aim.CanCollide, aim.Size = true, false, Vector3.one / 2
            aim.Position = at
            aim.Parent = workspace
            local ik = Instance.new("IKControl")
            ik.Type, ik.SmoothTime = Enum.IKControlType.LookAt, 0
            ik.ChainRoot, ik.EndEffector, ik.Target = parts[2], parts[count], aim
            ik.Weight = weight or 1
            ik.Parent = holder
            for _ = 1, 8 do RunService.Heartbeat:Wait() end
            local found = {}
            for _, m in motors do
                local axis, turn = m.Transform:ToAxisAngle()
                table.insert(found, axis[about or "X"] * math.deg(turn))
            end
            body:Destroy()
            aim:Destroy()
            return found
        end
        local function check(found, wanted, within)
            local shown = {}
            for i, value in wanted do
                table.insert(shown, math.abs(found[i] - value) < (within or 0.01) and "ok" or string.format("%.3f", found[i]))
            end
            print(table.concat(shown, " "))
        end
        local function from(distance, angle)
            local radians = math.rad(angle)
            return Vector3.new(0, 799 - math.cos(radians) * distance, -math.sin(radians) * distance)
        end
        check(chain(3, from(6, 40)), { -21.3737, -18.4059 })
        check(chain(4, from(3, 90)), { 11.3066, 17.8554, 11.8802 })
        check(chain(4, from(24, 1)), { -29.6364, -37.4156, -17.2611 })
        check(chain(3, Vector3.new(0, 796, -6)), { -9.2175, -8.7141 })
        check(chain(3, Vector3.new(0, 796, -6), 0.5), { -4.6086, -4.4793 }, 2e-4)
        check(chain(4, Vector3.new(0, 796, -6), 0.5), { -1.5772, -2.0736, -1.0188 })
        check(chain(5, Vector3.new(0, 796, -6), 1, 2), { 8.4507, 14.9733, 15.3649, 7.4352 })
        check(chain(3, Vector3.new(0, 798.0005, 6), 1, 1, "Y"), { 90, 90 })
    "#);
    assert_eq!(
        out,
        [
            "ok ok",
            "ok ok ok",
            "ok ok ok",
            "ok ok",
            "ok ok",
            "ok ok ok",
            "ok ok ok ok",
            "ok ok",
            "done"
        ]
    );
}

#[test]
fn a_control_solves_over_what_pre_simulation_wrote() {
    let out = arm(r#"
        local ik = control(0, 1)
        RunService.PreSimulation:Connect(function()
            joints.Shoulder.Transform = CFrame.Angles(0, 1, 0)
        end)
        frames(20)
        print(math.abs(joints.Shoulder.Transform:ToEulerAnglesXYZ()) > 0.1, math.abs(parts.Hand.CFrame.Z + 1.7) < 0.05)
        "#);
    assert_eq!(out, ["true true", "done"]);
}
