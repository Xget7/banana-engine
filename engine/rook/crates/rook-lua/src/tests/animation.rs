//! Animators through the Lua API, on rigs and KeyframeSequences the
//! scripts build, registered with KeyframeSequenceProvider so nothing is
//! downloaded.

use super::*;

mod composite_value_curve;
mod euler_rotation_curve;
mod float_curve;
mod marker_curve;
mod rotation_curve;
mod value_curve;
mod vector3_curve;

/// A rig with a Humanoid and a joint `Root` (HumanoidRootPart to
/// LowerTorso), in Workspace, and `ramp`: a registered Animation moving
/// LowerTorso from 0 to 10 studs in X over one second. `named` adds a
/// keyframe `Step` at 0.5 s and a marker `Hit` (Value `loud`) at 1 s.
const RIG: &str = r#"
local RunService = game:GetService("RunService")
local rig = Instance.new("Model")
rig.Name = "Rig"
local root = Instance.new("Part", rig)
root.Name = "HumanoidRootPart"
local torso = Instance.new("Part", rig)
torso.Name = "LowerTorso"
local joint = Instance.new("Motor6D", torso)
joint.Name = "Root"
joint.Part0 = root
joint.Part1 = torso
local humanoid = Instance.new("Humanoid", rig)
rig.Parent = workspace

local function keyframe(sequence, name, time, x)
    local k = Instance.new("Keyframe")
    k.Name = name
    k.Time = time
    local top = Instance.new("Pose")
    top.Name = "HumanoidRootPart"
    local pose = Instance.new("Pose")
    pose.Name = "LowerTorso"
    pose.CFrame = CFrame.new(x, 0, 0)
    top:AddSubPose(pose)
    k:AddPose(top)
    sequence:AddKeyframe(k)
    return k
end

local function sequence(looped, named)
    local s = Instance.new("KeyframeSequence")
    s.Loop = looped
    s.Priority = Enum.AnimationPriority.Movement
    keyframe(s, "Keyframe", 0, 0)
    if named then
        keyframe(s, "Step", 0.5, 5)
    end
    local last = keyframe(s, "Keyframe", 1, 10)
    if named then
        local marker = Instance.new("KeyframeMarker")
        marker.Name = "Hit"
        marker.Value = "loud"
        last:AddMarker(marker)
    end
    local a = Instance.new("Animation")
    a.Name = "Ramp"
    a.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(s)
    return a
end

local function frames(n)
    for _ = 1, n do
        RunService.Heartbeat:Wait()
    end
end

local function x()
    return math.floor(joint.Transform.Position.X * 100 + 0.5) / 100
end
"#;

fn rig(body: &str) -> String {
    format!("{RIG}\n{body}")
}

#[test]
fn humanoid_load_animation_makes_an_animator_and_a_track() {
    expect(
        &rig(r#"
            print(humanoid:FindFirstChildOfClass("Animator"))
            local track = humanoid:LoadAnimation(sequence(true))
            print(humanoid:FindFirstChildOfClass("Animator"), track.ClassName, track.Name, track.Parent)
            print(track.Animation.Name, track.IsPlaying, track.Length, track.Looped, track.Priority)
        "#),
        1,
        &[
            "nil",
            "Animator AnimationTrack Ramp nil",
            "Ramp false 1 true Enum.AnimationPriority.Movement",
        ],
    );
}

#[test]
fn a_playing_track_poses_its_rigs_joint() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            track:Play(0)
            print(track.IsPlaying, track.WeightCurrent, x())
            frames(30)
            print(x(), track.TimePosition > 0.45)
            track:Stop(0)
            frames(1)
            print(track.IsPlaying, x())
        "#),
        40,
        &["true 1 0", "5 true", "false 0"],
    );
}

#[test]
fn play_fades_the_weight_in() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            track:Play()
            print(track.WeightCurrent, track.WeightTarget)
            frames(3)
            print(track.WeightCurrent > 0.45 and track.WeightCurrent < 0.55)
            frames(6)
            print(track.WeightCurrent)
        "#),
        12,
        &["0 1", "true", "1"],
    );
}

#[test]
fn stop_fires_stopped_at_once_and_ended_after_the_fade() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            track.Stopped:Connect(function() print("stopped", track.IsPlaying) end)
            track.Ended:Connect(function() print("ended", track.WeightCurrent) end)
            track:Play(0)
            frames(2)
            track:Stop(0.1)
            print("asked")
            frames(10)
        "#),
        15,
        &["stopped false", "asked", "ended 0"],
    );
}

#[test]
fn an_unlooped_track_stops_at_its_end() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(false))
            track.Stopped:Connect(function() print("stopped", track.TimePosition) end)
            track:Play(0)
            frames(70)
            print(track.IsPlaying, x())
        "#),
        80,
        &["stopped 1", "false 0"],
    );
}

#[test]
fn keyframes_markers_and_loops_fire_as_they_are_passed() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true, true))
            track.KeyframeReached:Connect(function(name) print("keyframe", name) end)
            track:GetMarkerReachedSignal("Hit"):Connect(function(value) print("marker", value) end)
            track.DidLoop:Connect(function() print("loop") end)
            print(track:GetTimeOfKeyframe("Step"))
            track:Play(0)
            frames(65)
        "#),
        70,
        &["0.5", "keyframe Step", "marker loud", "loop"],
    );
}

#[test]
fn animation_played_fires_on_the_animator_and_the_humanoid() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            local animator = humanoid:FindFirstChildOfClass("Animator")
            animator.AnimationPlayed:Connect(function(t) print("animator", t == track) end)
            humanoid.AnimationPlayed:Connect(function(t) print("humanoid", t == track) end)
            track:Play()
            track:Play()
            print(#animator:GetPlayingAnimationTracks(), #humanoid:GetPlayingAnimationTracks())
            track:Stop()
            print("stopped", #animator:GetPlayingAnimationTracks(), track.IsPlaying)
            frames(7)
            print("ended", #animator:GetPlayingAnimationTracks())
        "#),
        10,
        &[
            "animator true",
            "humanoid true",
            "1 1",
            "stopped 1 false",
            "ended 0",
        ],
    );
}

#[test]
fn a_higher_priority_track_overrides_a_lower_one() {
    expect(
        &rig(r#"
            local low = humanoid:LoadAnimation(sequence(true))
            local high = humanoid:LoadAnimation(sequence(true))
            high.Priority = Enum.AnimationPriority.Action
            low:Play(0)
            frames(30)
            high:Play(0)
            frames(1)
            -- Only the high track's first frame shows: 10 studs / 60.
            print(x())
            high:AdjustWeight(0.5, 0)
            frames(1)
            print(x() > 0.1 and x() < 5)
        "#),
        40,
        &["0.17", "true"],
    );
}

#[test]
fn adjust_speed_and_time_position_move_the_track() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            track:Play(0, 1, 0)
            track.TimePosition = 0.25
            frames(1)
            print(track.Speed, x())
            track:AdjustSpeed(2)
            frames(15)
            print(x())
        "#),
        20,
        &["0 2.5", "7.5"],
    );
}

#[test]
fn load_animation_needs_the_animator_in_the_game() {
    expect(
        r#"
            local humanoid = Instance.new("Humanoid")
            local ok, err = pcall(function()
                return humanoid:LoadAnimation(Instance.new("Animation"))
            end)
            print(ok, err)
        "#,
        1,
        &[
            "false LoadAnimation requires the Humanoid object (Humanoid) to be a descendant of the game object",
        ],
    );
}

/// A Pose of Weight 0 only holds the poses under it: it keys nothing, so
/// its joint goes on between the keyframes that do key it, while the
/// poses under it still key theirs. Roblox's own idle variant has one
/// for each arm joint on two keyframes of three; read as keys, they
/// snapped the arms to rest 40 times a second.
#[test]
fn a_pose_of_weight_zero_keys_nothing() {
    expect(
        &rig(r#"
            local upper = Instance.new("Part", rig)
            upper.Name = "UpperTorso"
            local waist = Instance.new("Motor6D", upper)
            waist.Name = "Waist"
            waist.Part0 = torso
            waist.Part1 = upper
            local s = Instance.new("KeyframeSequence")
            for _, key in { { 0, 10, 1, 0 }, { 0.5, 0, 0, 4 }, { 1, 10, 1, 0 } } do
                local k = Instance.new("Keyframe")
                k.Time = key[1]
                local top = Instance.new("Pose")
                top.Name = "HumanoidRootPart"
                local lower = Instance.new("Pose")
                lower.Name = "LowerTorso"
                lower.CFrame = CFrame.new(key[2], 0, 0)
                lower.Weight = key[3]
                local upperPose = Instance.new("Pose")
                upperPose.Name = "UpperTorso"
                upperPose.CFrame = CFrame.new(key[4], 0, 0)
                lower:AddSubPose(upperPose)
                top:AddSubPose(lower)
                k:AddPose(top)
                s:AddKeyframe(k)
            end
            print(Instance.new("Pose").Weight)
            local a = Instance.new("Animation")
            a.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(s)
            local track = humanoid:LoadAnimation(a)
            track:Play(0)
            frames(30)
            print(x(), math.floor(waist.Transform.Position.X + 0.5))
        "#),
        40,
        &["1", "10 4"],
    );
}

#[test]
fn a_destroyed_track_lets_its_joint_rest() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            track:Play(0)
            frames(30)
            print(x())
            track:Destroy()
            frames(1)
            print(x())
        "#),
        40,
        &["5", "0"],
    );
}

#[test]
fn get_track_by_animation_id_matches_loaded_identity_and_lifecycle() {
    expect(
        &rig(r#"
            local original = humanoid:LoadAnimation(sequence(true))
            local animator = humanoid:FindFirstChildOfClass("Animator")
            local a = original.Animation
            local old = a.AnimationId
            local first = animator:LoadAnimation(a)
            local second = animator:LoadAnimation(a)
            local unloaded = Instance.new("Animation")
            unloaded.AnimationId = "rbxassetid://909"
            local pending = animator:LoadAnimation(unloaded)
            local gone = Instance.new("Animation")
            gone.AnimationId = "rbxassetid://777"
            local fromGone = animator:LoadAnimation(gone)
            gone:Destroy()
            print("first", animator:GetTrackByAnimationId(old) == original, animator:GetTrackByAnimationId(old) == first)
            print("pending", animator:GetTrackByAnimationId(unloaded.AnimationId) == pending, pending.Length)
            print("animationDestroyed", animator:GetTrackByAnimationId("rbxassetid://777") == fromGone)
            print("missing", animator:GetTrackByAnimationId("rbxassetid://404") == nil)
            a.AnimationId = "rbxassetid://changed"
            print("identity", animator:GetTrackByAnimationId(old) == original, animator:GetTrackByAnimationId("rbxassetid://changed") == nil)
            original:Play(0)
            original:Stop(0)
            frames(2)
            print("stopped", original.IsPlaying, animator:GetTrackByAnimationId(old) == original)
            original:Destroy()
            print("destroyed", animator:GetTrackByAnimationId(old) == first)
            first:Destroy()
            print("destroyed2", animator:GetTrackByAnimationId(old) == second)
            second:Destroy()
            print("none", animator:GetTrackByAnimationId(old) == nil)
            local okNil, eNil = pcall(function() animator:GetTrackByAnimationId() end)
            local okType, eType = pcall(function() animator:GetTrackByAnimationId({}) end)
            print("invalid", okNil, eNil, okType, eType)
        "#),
        4,
        &[
            "first true false",
            "pending true 0",
            "animationDestroyed true",
            "missing true",
            "identity true true",
            "stopped false true",
            "destroyed true",
            "destroyed2 true",
            "none true",
            "invalid false Argument 1 missing or nil false Unable to cast Array to ContentId",
        ],
    );
}

fn run_command_bar(source: &str, frames: u32) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in("CommandBar", "CommandBar", source)
        .unwrap();
    super::finish(&rt, frames)
}

#[test]
fn step_animations_advances_the_animator_pose_markers_and_events() {
    let out = run_command_bar(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true, true))
            local animator = humanoid:FindFirstChildOfClass("Animator")
            track.KeyframeReached:Connect(function(name) print("keyframe", name) end)
            track:GetMarkerReachedSignal("Hit"):Connect(function(value) print("marker", value) end)
            track.DidLoop:Connect(function() print("loop") end)
            track.Ended:Connect(function() print("ended", track.IsPlaying) end)
            track:Play(0)
            print("start", x(), track.TimePosition, track.IsPlaying)
            animator:StepAnimations(0.25)
            print("quarter", x(), track.TimePosition)
            animator:StepAnimations(0.25)
            print("half", x(), track.TimePosition)
            animator:StepAnimations(0.5)
            print("looped", x(), track.TimePosition)
            track:Stop(0)
            animator:StepAnimations(0)
            print("stopped", x(), track.IsPlaying)
            local okNil, eNil = pcall(function() animator:StepAnimations() end)
            local okBad, eBad = pcall(function() animator:StepAnimations("x") end)
            print("invalid", okNil, eNil, okBad, eBad)
        "#),
        0,
    );
    assert_eq!(
        out,
        [
            "start 0 0 true",
            "quarter 2.5 0.25",
            "keyframe Step",
            "half 5 0.5",
            "marker loud",
            "loop",
            "looped 0 0",
            "ended false",
            "stopped 0 false",
            "invalid false Argument 1 missing or nil false invalid argument #1 to 'StepAnimations' (number expected, got string)",
        ],
        "\nsource output: {out:?}"
    );
}

#[test]
fn step_animations_is_denied_to_game_scripts() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            local animator = humanoid:FindFirstChildOfClass("Animator")
            local ok, err = pcall(function() animator:StepAnimations(0.5) end)
            print(ok, err, x(), track.TimePosition)
        "#),
        1,
        &["false The current thread cannot call 'StepAnimations' (lacking capability Plugin) 0 0"],
    );
}

#[test]
fn apply_joint_velocities_skips_joined_parts_and_drives_detached_motors() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            local animator = humanoid:FindFirstChildOfClass("Animator")
            local function velocity(v)
                return string.format("%.2f, %.2f, %.2f", v.X, v.Y, v.Z)
            end
            track:Play(0, 1, 2)
            track.TimePosition = 0.25
            print("default", velocity(joint.Part1.AssemblyLinearVelocity))
            animator:ApplyJointVelocities({joint})
            print("joined", velocity(joint.Part1.AssemblyLinearVelocity))
            joint.Parent = nil
            joint.Part0.AssemblyLinearVelocity = Vector3.new(5, 0, 0)
            joint.Part1.AssemblyLinearVelocity = Vector3.new(0, 0, 0)
            animator:ApplyJointVelocities({joint})
            print("detached", velocity(joint.Part1.AssemblyLinearVelocity))
            joint.Part0.CFrame = CFrame.Angles(0, math.pi / 2, 0)
            joint.Part0.AssemblyLinearVelocity = Vector3.new(5, 0, 0)
            joint.Part1.AssemblyLinearVelocity = Vector3.new(0, 0, 0)
            animator:ApplyJointVelocities({joint})
            print("rotated", velocity(joint.Part1.AssemblyLinearVelocity))
            local okNil, eNil = pcall(function() animator:ApplyJointVelocities() end)
            local okType, eType = pcall(function() animator:ApplyJointVelocities("x") end)
            local okBad, eBad = pcall(function() animator:ApplyJointVelocities({Instance.new("Part")}) end)
            print("invalid", okNil, eNil, okType, eType, okBad, eBad)
        "#),
        1,
        &[
            "default 0.00, 0.00, 0.00",
            "joined 0.00, 0.00, 0.00",
            "detached 25.00, 0.00, 0.00",
            "rotated 5.00, 0.00, -20.00",
            "invalid false Argument 1 missing or nil false Unable to cast string to Array false ApplyJointVelocities expects an array of Motor6D instances",
        ],
    );
}

#[test]
fn apply_joint_velocities_transfers_angular_velocity() {
    expect(
        &rig(r#"
            local s = Instance.new("KeyframeSequence")
            s.Loop = true
            for i = 0, 1 do
                local k = Instance.new("Keyframe")
                k.Time = i
                local top = Instance.new("Pose")
                top.Name = "HumanoidRootPart"
                local pose = Instance.new("Pose")
                pose.Name = "LowerTorso"
                pose.CFrame = CFrame.Angles(0, i * math.pi / 2, 0)
                top:AddSubPose(pose)
                k:AddPose(top)
                s:AddKeyframe(k)
            end
            local a = Instance.new("Animation")
            a.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(s)
            local track = humanoid:LoadAnimation(a)
            local animator = humanoid:FindFirstChildOfClass("Animator")
            track:Play(0, 1, 1)
            track.TimePosition = 0.5
            joint.Parent = nil
            joint.Part0.AssemblyLinearVelocity = Vector3.new(0, 0, 0)
            joint.Part1.AssemblyLinearVelocity = Vector3.new(0, 0, 0)
            animator:ApplyJointVelocities({joint})
            local w = joint.Part1.AssemblyAngularVelocity
            print(string.format("%.2f, %.2f, %.2f", w.X, w.Y, w.Z))
        "#),
        1,
        &["0.00, 1.57, 0.00"],
    );
}

#[test]
fn track_parameters_follow_measured_acceptance_and_errors() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true, true))
            print("unset", track:GetParameter("Speed"), next(track:GetParameterDefaults()))
            track:SetParameter("Speed", 2)
            track:SetParameter("Flag", true)
            track:SetParameter("Name", "walk")
            track:SetParameter("Turn", Vector3.new(1, 2, 3))
            print("set", track:GetParameter("Speed"), track:GetParameter("Flag"), track:GetParameter("Name"), typeof(track:GetParameter("Turn")))
            local other = humanoid:LoadAnimation(sequence(true))
            print("other", other:GetParameter("Speed"))
            track:Play(0)
            frames(2)
            track:AdjustSpeed(-1)
            frames(2)
            track:Stop(0)
            frames(1)
            track:Play(0)
            frames(1)
            print("kept", track:GetParameter("Speed"))
            local okClear, errClear = pcall(function() track:SetParameter("Speed", nil) end)
            print("clear", okClear, errClear, track:GetParameter("Speed"))
            track:SetParameter("Bad", 0/0)
            print("sanitized", track:GetParameter("Bad"))
            local okGet, errGet = pcall(function() track:GetParameter() end)
            local okNil, errNil = pcall(function() track:GetParameter(nil) end)
            local okType, errType = pcall(function() track:GetParameter({}) end)
            local okSetMissing, errSetMissing = pcall(function() track:SetParameter() end)
            local okKeyNil, errKeyNil = pcall(function() track:SetParameter(nil, 1) end)
            local okKey, errKey = pcall(function() track:SetParameter({}, 1) end)
            local callback = function() end
            local okValue, errValue = pcall(function() track:SetParameter("Callback", callback) end)
            print("get", okGet, errGet, okNil, errNil, okType, errType)
            print("set", okSetMissing, errSetMissing, okKeyNil, errKeyNil, okKey, errKey, okValue, errValue)
            print("callback", track:GetParameter("Callback") == nil, typeof(track:GetParameter("Callback")))
            local tableKey = {}
            local okTable = pcall(function() track:SetParameter(tableKey, 42) end)
            print("table", okTable, track:GetParameter(tableKey), track:GetParameter({}), track:GetParameter(tostring(tableKey)))
            track:SetParameter(12, 34)
            print("number", track:GetParameter(12), track:GetParameter("12"))
            local function read(key)
                local ok, v = pcall(function() return track:GetParameter(key) end)
                return if ok then tostring(v) else "error"
            end
            track:SetParameter({}, 17)
            print("table-alias", read({}), read(""), read("table"), read(true), read(false), read(Vector3.one), read(function() end))
            track:SetParameter("Prior", 19)
            track:SetParameter("Prior", function() end)
            print("prior", read("Prior"))
            track:SetParameter(false, 21)
            print("bool", read(false), read("false"), read({}), read(true))
            track:SetParameter(3.5, 23)
            print("numeric", read("3.5"), read(3.5), read({}))
            track:Destroy()
            print("destroyed", track:GetParameter("Flag"), next(track:GetParameterDefaults()))
        "#),
        12,
        &[
            "unset nil nil",
            "set 2 true walk Vector3",
            "other nil",
            "kept 2",
            "clear false Argument 2 missing or nil 2",
            "WARN AnimationTrack:SetParameter: parameter \"Bad\" must be finite; using 0",
            "sanitized 0",
            "get false Argument 1 missing or nil false Argument 1 missing or nil true nil",
            "set false Argument 1 missing or nil false Argument 1 missing or nil true nil true nil",
            "callback true nil",
            "table true 42 42 nil",
            "number 34 34",
            "table-alias 17 nil nil nil nil nil nil",
            "prior 19",
            "bool 21 21 17 nil",
            "numeric 23 23 17",
            "destroyed true nil",
        ],
    );
}

#[test]
fn track_parameters_distinguish_typed_key_values_and_aliases() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            local model = Instance.new("Model")
            local root = Instance.new("Part")
            local groups = {
                {"function", function() end, function() end},
                {"table", {}, {}},
                {"buffer", buffer.create(1), buffer.create(2)},
                {"thread", coroutine.create(function() end), coroutine.create(function() end)},
                {"Vector3", Vector3.one, Vector3.zero},
                {"Color3", Color3.new(), Color3.new(1, 0, 0)},
                {"CFrame", CFrame.new(), CFrame.new(1, 2, 3)},
                {"Instance", root, model},
            }
            for i, row in groups do
                local ok = pcall(function() track:SetParameter(row[2], i) end)
                print("set", row[1], ok)
            end
            for _, row in groups do
                local ok, a, b = pcall(function()
                    return track:GetParameter(row[2]), track:GetParameter(row[3])
                end)
                print("read", row[1], ok, if ok then tostring(a) else "error", tostring(b))
            end
        "#),
        1,
        &[
            "set function true",
            "set table true",
            "set buffer true",
            "set thread true",
            "set Vector3 true",
            "set Color3 true",
            "set CFrame true",
            "set Instance true",
            "read function true 1 1",
            "read table true 2 2",
            "read buffer true 3 nil",
            "read thread true 4 4",
            "read Vector3 true 5 6",
            "read Color3 true 6 nil",
            "read CFrame true 7 nil",
            "read Instance true 8 8",
        ],
    );
}

#[test]
fn register_evaluation_parallel_callback_stays_explicitly_unimplemented() {
    expect(
        r#"
            local animator = Instance.new("Animator")
            local ok, err = pcall(function()
                animator:RegisterEvaluationParallelCallback(function() end)
            end)
            print(ok, err)
        "#,
        0,
        &["false Animator:RegisterEvaluationParallelCallback is not implemented in Rook yet"],
    );
}

#[test]
fn keyframe_sequence_provider_copies_registered_sequences() {
    expect(
        r#"
            local provider = game:GetService("KeyframeSequenceProvider")
            local s = Instance.new("KeyframeSequence")
            s.Name = "Ramp"
            local k = Instance.new("Keyframe")
            k.Name = "Step"
            k.Time = 0.5
            local top = Instance.new("Pose")
            top.Name = "HumanoidRootPart"
            local pose = Instance.new("Pose")
            pose.Name = "LowerTorso"
            top:AddSubPose(pose)
            k:AddPose(top)
            s:AddKeyframe(k)
            local id = provider:RegisterKeyframeSequence(s)
            local a = provider:GetKeyframeSequenceAsync(id)
            local b = provider:GetKeyframeSequenceAsync(id)
            print(id, a.ClassName, a.Name, a ~= b, a.Parent)
            print(#a:GetKeyframes(), a:GetKeyframes()[1].Name, a:GetKeyframes()[1].Time)
            a.Name = "Changed"
            a:GetKeyframes()[1]:Destroy()
            print(b.Name, #b:GetKeyframes(), s.Name, #s:GetKeyframes())
            local extra = Instance.new("Keyframe")
            extra.Time = 1
            s:AddKeyframe(extra)
            print(#s:GetKeyframes(), #provider:GetKeyframeSequenceAsync(id):GetKeyframes())
            s:Destroy()
            local c = provider:GetKeyframeSequenceAsync(id)
            print(c.Name, #c:GetKeyframes())
            b:Destroy()
            print(provider:GetKeyframeSequenceAsync(id).Name)
        "#,
        0,
        &[
            "rbxtemp://0 KeyframeSequence Ramp true nil",
            "1 Step 0.5",
            "Ramp 1 Ramp 1",
            "2 1",
            "Ramp 1",
            "Ramp",
        ],
    );
}

#[test]
fn keyframe_sequence_provider_rejects_invalid_ids() {
    expect(
        r#"
            local provider = game:GetService("KeyframeSequenceProvider")
            local function attempt(id)
                local ok, err = pcall(function() return provider:GetKeyframeSequenceAsync(id) end)
                print(ok, err)
            end
            attempt("rbxtemp://999")
            attempt("not a content id")
            attempt({})
            local missing, reason = pcall(function() return provider:GetKeyframeSequenceAsync() end)
            print(missing, reason)
            local s = Instance.new("KeyframeSequence")
            local id = provider:RegisterKeyframeSequence(s)
            local ok, err = pcall(function() return provider:RegisterKeyframeSequence(Instance.new("Part")) end)
            print(ok, err)
            print(provider:GetKeyframeSequenceAsync(id) ~= provider:GetKeyframeSequenceAsync(id))
        "#,
        0,
        &[
            "false KeyframeSequenceProvider:GetKeyframeSequenceAsync() failed: no KeyframeSequence is registered as rbxtemp://999",
            "false KeyframeSequenceProvider:GetKeyframeSequenceAsync() failed: \"not a content id\" is not an animation content id",
            "false invalid argument #1 to 'GetKeyframeSequenceAsync' (string expected, got table)",
            "false Argument 1 missing or nil",
            "false Unable to cast value to Object",
            "true",
        ],
    );
}

#[test]
fn keyframe_sequence_provider_pages_are_empty_and_finished() {
    expect(
        r#"
            local provider = game:GetService("KeyframeSequenceProvider")
            local p = provider:GetAnimations(1)
            print(p.ClassName, p:IsA("Pages"), p:IsA("InventoryPages"), p.IsFinished, #p:GetCurrentPage())
            p:AdvanceToNextPageAsync()
            print(p.IsFinished, #p:GetCurrentPage())
            local q = provider:GetAnimationsAsync(1)
            print(q.ClassName, q.IsFinished, #q:GetCurrentPage())
            print(pcall(function() return provider:GetAnimations() end))
            print(pcall(function() return provider:GetAnimationsAsync("x") end))
        "#,
        0,
        &[
            "InventoryPages true true true 0",
            "true 0",
            "InventoryPages true 0",
            "false Argument 1 missing or nil",
            "false invalid argument #1 to 'GetAnimationsAsync' (number expected, got string)",
        ],
    );
}

#[test]
fn registered_sequences_are_independent_per_runtime() {
    let first = run(
        r#"
            local provider = game:GetService("KeyframeSequenceProvider")
            local s = Instance.new("KeyframeSequence")
            s.Name = "First"
            local id = provider:RegisterKeyframeSequence(s)
            print(id, provider:GetKeyframeSequenceAsync(id).Name)
        "#,
        0,
    );
    let second = run(
        r#"
            local provider = game:GetService("KeyframeSequenceProvider")
            local ok = pcall(function() return provider:GetKeyframeSequenceAsync("rbxtemp://0") end)
            local s = Instance.new("KeyframeSequence")
            s.Name = "Second"
            local id = provider:RegisterKeyframeSequence(s)
            print(ok, id, provider:GetKeyframeSequenceAsync(id).Name)
        "#,
        0,
    );
    assert_eq!(first, ["rbxtemp://0 First"]);
    assert_eq!(second, ["false rbxtemp://0 Second"]);
}

#[test]
fn get_keyframe_sequence_async_returns_an_assets_sequence() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
            local ok, sequence = pcall(function()
                return game:GetService("KeyframeSequenceProvider"):GetKeyframeSequenceAsync("rbxassetid://42")
            end)
            print(ok, sequence.ClassName, sequence.Name, sequence.Parent, #sequence:GetKeyframes())
        "#,
        None,
    )
    .unwrap();
    let requests = rt.take_asset_requests();
    assert_eq!(requests.len(), 1);
    let (request, asset) = requests[0];
    assert_eq!(asset, 42);
    let model = rt.world_mut().dom.create_by_name("Model").unwrap();
    let sequence = rt
        .world_mut()
        .dom
        .create_by_name("KeyframeSequence")
        .unwrap();
    rt.world_mut()
        .dom
        .set_name(sequence, "Loaded".into())
        .unwrap();
    rt.world_mut()
        .dom
        .set_parent(sequence, Some(model))
        .unwrap();
    rt.deliver_asset(request, Ok(model));
    let out: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["true KeyframeSequence Loaded nil 0"]);
    assert!(rt.world().dom.is_destroyed(model));
}

#[test]
fn get_keyframe_sequence_async_reports_a_failed_asset() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
            local ok, err = pcall(function()
                return game:GetService("KeyframeSequenceProvider"):GetKeyframeSequenceAsync("rbxassetid://7")
            end)
            print(ok, err)
        "#,
        None,
    )
    .unwrap();
    let (request, asset) = rt.take_asset_requests()[0];
    assert_eq!(asset, 7);
    rt.deliver_asset(request, Err(rook_content::FailureKind::NotFound));
    let out: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["false Request asset was not found"]);
}

#[test]
fn animation_clip_provider_copies_registered_clips() {
    expect(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local s = Instance.new("KeyframeSequence")
            s.Name = "Wave"
            local k = Instance.new("Keyframe")
            k.Name = "Step"
            k.Time = 0.5
            s:AddKeyframe(k)
            local id = provider:RegisterAnimationClip(s)
            local active = provider:RegisterActiveAnimationClip(s)
            print(id, active)
            local a = provider:GetAnimationClipAsync(id)
            local b = provider:GetAnimationClipAsync(id)
            print(a.ClassName, a.Name, a ~= b, a.Parent)
            print(#a:GetKeyframes(), a:GetKeyframes()[1].Name, a:GetKeyframes()[1].Time)
            a.Name = "Changed"
            a:GetKeyframes()[1]:Destroy()
            print(b.Name, #b:GetKeyframes(), s.Name, #s:GetKeyframes())
            local extra = Instance.new("Keyframe")
            s:AddKeyframe(extra)
            print(#s:GetKeyframes(), #provider:GetAnimationClipAsync(id):GetKeyframes())
            print(provider:GetAnimationClipAsync(active).Name)
            s:Destroy()
            print(provider:GetAnimationClipAsync(id).Name)
            b:Destroy()
            print(provider:GetAnimationClipAsync(id).Name)
        "#,
        0,
        &[
            "rbxtemp://0 active://1",
            "KeyframeSequence Wave true nil",
            "1 Step 0.5",
            "Wave 1 Wave 1",
            "2 1",
            "Wave",
            "Wave",
            "Wave",
        ],
    );
}

#[test]
fn animation_clip_provider_rejects_invalid_ids_and_inputs() {
    expect(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local function attempt(id)
                local ok, err = pcall(function() return provider:GetAnimationClipAsync(id) end)
                print(ok, err)
            end
            attempt("rbxtemp://999")
            attempt("active://999")
            attempt("not a content id")
            attempt({})
            local missing, reason = pcall(function() return provider:GetAnimationClipAsync() end)
            print(missing, reason)
            print(pcall(function() return provider:RegisterAnimationClip(Instance.new("Part")) end))
            print(pcall(function() return provider:RegisterAnimationClip() end))
            print(pcall(function() return provider:RegisterActiveAnimationClip(Instance.new("Part")) end))
        "#,
        0,
        &[
            "false AnimationClipProvider:GetAnimationClipAsync() failed: no AnimationClip is registered as rbxtemp://999",
            "false AnimationClipProvider:GetAnimationClipAsync() failed: no AnimationClip is registered as active://999",
            "false AnimationClipProvider:GetAnimationClipAsync() failed: \"not a content id\" is not an animation content id",
            "false invalid argument #1 to 'GetAnimationClipAsync' (string expected, got table)",
            "false Argument 1 missing or nil",
            "false Unable to cast value to Object",
            "false Argument 1 missing or nil",
            "false Unable to cast value to Object",
        ],
    );
}

#[test]
fn animation_clip_provider_pages_are_empty_and_finished() {
    expect(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local p = provider:GetAnimations(1)
            print(p.ClassName, p:IsA("Pages"), p:IsA("InventoryPages"), p.IsFinished, #p:GetCurrentPage())
            p:AdvanceToNextPageAsync()
            print(p.IsFinished, #p:GetCurrentPage())
            local q = provider:GetAnimationsAsync(1)
            print(q.ClassName, q.IsFinished, #q:GetCurrentPage())
            print(pcall(function() return provider:GetAnimations() end))
            print(pcall(function() return provider:GetAnimationsAsync("x") end))
        "#,
        0,
        &[
            "InventoryPages true true true 0",
            "true 0",
            "InventoryPages true 0",
            "false Argument 1 missing or nil",
            "false invalid argument #1 to 'GetAnimationsAsync' (number expected, got string)",
        ],
    );
}

#[test]
fn registered_animation_clips_are_independent_per_runtime() {
    let first = run(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local s = Instance.new("KeyframeSequence")
            s.Name = "First"
            local id = provider:RegisterAnimationClip(s)
            print(id, provider:GetAnimationClipAsync(id).Name)
        "#,
        0,
    );
    let second = run(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local ok = pcall(function() return provider:GetAnimationClipAsync("rbxtemp://0") end)
            local s = Instance.new("KeyframeSequence")
            s.Name = "Second"
            local id = provider:RegisterAnimationClip(s)
            print(ok, id, provider:GetAnimationClipAsync(id).Name)
        "#,
        0,
    );
    assert_eq!(first, ["rbxtemp://0 First"]);
    assert_eq!(second, ["false rbxtemp://0 Second"]);
}

#[test]
fn registered_animation_clips_play_on_a_track() {
    expect(
        &rig(r#"
            local s = Instance.new("KeyframeSequence")
            s.Loop = true
            local function key(time, x)
                local k = Instance.new("Keyframe")
                k.Time = time
                local top = Instance.new("Pose")
                top.Name = "HumanoidRootPart"
                local pose = Instance.new("Pose")
                pose.Name = "LowerTorso"
                pose.CFrame = CFrame.new(x, 0, 0)
                top:AddSubPose(pose)
                k:AddPose(top)
                s:AddKeyframe(k)
            end
            key(0, 0)
            key(1, 10)
            local provider = game:GetService("AnimationClipProvider")
            local a = Instance.new("Animation")
            a.AnimationId = provider:RegisterAnimationClip(s)
            local track = humanoid:LoadAnimation(a)
            track:Play(0)
            frames(30)
            print(track.Length, track.Looped, x())
            track:Stop(0)
            frames(1)
            print(x())
            local b = Instance.new("Animation")
            b.AnimationId = provider:RegisterActiveAnimationClip(s)
            local active = humanoid:LoadAnimation(b)
            active:Play(0)
            frames(30)
            print(x())
        "#),
        70,
        &["1 true 5", "0", "5"],
    );
}

#[test]
fn animation_clip_provider_keeps_deprecated_members_denied() {
    expect(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            print(pcall(function() return provider:GetAnimationClip("rbxassetid://1") end))
            print(pcall(function() return provider:GetAnimationClipById(1, true) end))
        "#,
        0,
        &[
            "false The current thread cannot call 'GetAnimationClip' (lacking capability Plugin)",
            "false The current thread cannot call 'GetAnimationClipById' (lacking capability Plugin)",
        ],
    );
}

#[test]
fn get_animation_clip_async_returns_an_assets_clip() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
            local ok, clip = pcall(function()
                return game:GetService("AnimationClipProvider"):GetAnimationClipAsync("rbxassetid://42")
            end)
            print(ok, clip.ClassName, clip.Name, clip.Parent, #clip:GetKeyframes())
        "#,
        None,
    )
    .unwrap();
    let requests = rt.take_asset_requests();
    assert_eq!(requests.len(), 1);
    let (request, asset) = requests[0];
    assert_eq!(asset, 42);
    let model = rt.world_mut().dom.create_by_name("Model").unwrap();
    let sequence = rt
        .world_mut()
        .dom
        .create_by_name("KeyframeSequence")
        .unwrap();
    rt.world_mut()
        .dom
        .set_name(sequence, "Loaded".into())
        .unwrap();
    rt.world_mut()
        .dom
        .set_parent(sequence, Some(model))
        .unwrap();
    rt.deliver_asset(request, Ok(model));
    let out: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["true KeyframeSequence Loaded nil 0"]);
    assert!(rt.world().dom.is_destroyed(model));
}

#[test]
fn get_animation_clip_async_reports_a_failed_asset() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
            local ok, err = pcall(function()
                return game:GetService("AnimationClipProvider"):GetAnimationClipAsync("rbxassetid://7")
            end)
            print(ok, err)
        "#,
        None,
    )
    .unwrap();
    let (request, asset) = rt.take_asset_requests()[0];
    assert_eq!(asset, 7);
    rt.deliver_asset(request, Err(rook_content::FailureKind::NotFound));
    let out: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["false Request asset was not found"]);
}

#[test]
fn get_clip_evaluator_reports_explicit_unimplemented_fallback() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local s = Instance.new("KeyframeSequence")
            local k = Instance.new("Keyframe")
            k.Time = 1
            s:AddKeyframe(k)
            local hash = provider:RegisterAnimationClip(s)
            local active = provider:RegisterActiveAnimationClip(s)
            local function attempt(label, id)
                local ok, result = pcall(function()
                    return provider:GetClipEvaluatorAsync(id)
                end)
                print(label, ok, result)
            end
            attempt("hash", hash)
            attempt("active", active)
            attempt("asset", "rbxassetid://42")
            attempt("malformed", "not a content id")
            attempt("table", {})
            attempt("number", 42)
            print("missing", pcall(function()
                return provider:GetClipEvaluatorAsync()
            end))
        "#,
        None,
    )
    .unwrap();
    assert!(rt.take_asset_requests().is_empty());
    let out: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
    let message = "AnimationClipProvider:GetClipEvaluatorAsync is not implemented in Rook yet";
    assert_eq!(
        out,
        [
            format!("hash false {message}"),
            format!("active false {message}"),
            format!("asset false {message}"),
            format!("malformed false {message}"),
            format!("table false {message}"),
            format!("number false {message}"),
            format!("missing false {message}"),
        ]
    );
}

#[test]
fn track_parameters_use_buffer_length_across_mutations() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            local lengths = {0,1,2,3,4,8,16,257}
            for _,n in lengths do
                track:SetParameter(buffer.create(n),100+n)
            end
            for _,n in lengths do
                local key = buffer.fromstring(string.rep("x",n))
                assert(track:GetParameter(key) == 100+n)
                if n>0 then buffer.writeu8(key,0,0) end
                assert(track:GetParameter(key) == 100+n)
            end
            track:SetParameter(buffer.fromstring("abc"),42)
            print(track:GetParameter(buffer.fromstring("abd")),track:GetParameter("abc"))
        "#),
        0,
        &["42 nil"],
    );
}
