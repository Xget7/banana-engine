//! Animators through the Lua API, on rigs and KeyframeSequences the
//! scripts build, registered with KeyframeSequenceProvider so nothing is
//! downloaded.

use super::*;
use crate::characters_area::AT;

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
            "Ramp false 0 true Enum.AnimationPriority.Movement",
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
        &["true 1 0", "5 true", "false 5"],
    );
}

#[test]
fn play_fades_the_weight_in() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            print(track.WeightCurrent, track.WeightTarget)
            track:Play()
            print(track.WeightCurrent, track.WeightTarget)
            frames(3)
            print(track.WeightCurrent > 0.45 and track.WeightCurrent < 0.55)
            frames(6)
            print(track.WeightCurrent)
        "#),
        12,
        &["0 0", "0 1", "true", "1"],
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
            task.wait()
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
fn an_animator_drives_an_animation_constraint_and_velocities_refuse_it() {
    expect(
        &rig(r#"
            local hand = Instance.new("Part")
            hand.Name = "Hand"
            hand.Parent = rig
            local near, far = Instance.new("Attachment"), Instance.new("Attachment")
            near.Parent, far.Parent = torso, hand
            local held = Instance.new("AnimationConstraint")
            held.IsKinematic = true
            held.Attachment0, held.Attachment1 = near, far
            held.Parent = hand
            local s = Instance.new("KeyframeSequence")
            for _, time in { 0, 1 } do
                local key = Instance.new("Keyframe")
                key.Time = time
                local root, pose = Instance.new("Pose"), Instance.new("Pose")
                root.Name, pose.Name = "LowerTorso", "Hand"
                pose.CFrame = CFrame.new(1, 0, 0)
                pose.Parent = root
                root.Parent = key
                key.Parent = s
            end
            local a = Instance.new("Animation")
            a.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(s)
            humanoid:LoadAnimation(a):Play(0)
            frames(10)
            print(held.Transform.Position.X)
            local animator = humanoid:FindFirstChildOfClass("Animator")
            print((pcall(animator.ApplyJointVelocities, animator, { held })))
        "#),
        20,
        &["1", "false"],
    );
}

/// Rows of the Studio probes `anim_tracks` and `anim_blend`.
#[test]
fn a_track_stops_keeps_and_restarts_as_in_studio() {
    let rows = [
        (
            "track:Play(0) frames(30) track:Stop(0) frames(1)",
            "false 1 0 5",
            "Stopped,Ended",
        ),
        (
            "track:Play(0) frames(30) track:AdjustWeight(0, 0) frames(1)",
            "false 0 0 5",
            "Stopped,Ended",
        ),
        (
            "track:Play(0) frames(30) track:AdjustWeight(0, 0.1) frames(12)",
            "false 0 0 0",
            "Stopped,Ended",
        ),
        ("track:Play(0, 0) frames(1)", "false 0 0 0", "Stopped,Ended"),
        (
            "track:Play(0) frames(30) track:Play(0, 1, 0) frames(1)",
            "true 1 1 0",
            "",
        ),
        (
            "track.Looped = false track:Play(0, 1, 0) track.TimePosition = 1 frames(12)",
            "false 1 1 10",
            "Stopped",
        ),
        (
            "track:Play(0, 1, 0) track.TimePosition = 0.5 frames(1) track:Destroy() frames(12)",
            "true 1 1 5",
            "",
        ),
        (
            "track:Play(0, 1, 0) track.TimePosition = 0.5 frames(1) rig.Parent = nil frames(12)",
            "true 1 1 5",
            "",
        ),
    ];
    for (steps, state, events) in rows {
        let body = format!(
            r#"
            local track = humanoid:LoadAnimation(sequence(true))
            local events = {{}}
            for _, name in {{ "Stopped", "Ended" }} do
                track[name]:Connect(function() table.insert(events, name) end)
            end
            {steps}
            print(track.IsPlaying, track.WeightCurrent, track.WeightTarget, math.floor(x() + 0.5))
            print("[" .. table.concat(events, ",") .. "]")
        "#
        );
        expect(&rig(&body), 90, &[state, &format!("[{events}]")]);
    }
}

#[test]
fn get_track_by_animation_id_finds_only_a_running_track() {
    expect(
        &rig(r#"
            local animation = sequence(true)
            local id = animation.AnimationId
            local track = humanoid:LoadAnimation(animation)
            local animator = humanoid:FindFirstChildOfClass("Animator")
            local function show(label)
                local found = animator:GetTrackByAnimationId(id)
                print(label, found == track, found == nil)
            end
            show("loaded")
            frames(2)
            show("ready")
            track:Play(0)
            show("playing at once")
            frames(2)
            show("playing")
            local second = animator:LoadAnimation(animation)
            show("two loaded")
            second:Play(0)
            frames(2)
            show("two playing")
            track:Stop(0)
            second:Stop(0)
            frames(3)
            show("stopped")
            track:Destroy()
            show("destroyed")
            print("missing", animator:GetTrackByAnimationId("rbxassetid://404"))
            print("nil", pcall(function() animator:GetTrackByAnimationId() end))
            print("table", pcall(function() animator:GetTrackByAnimationId({}) end))
        "#),
        20,
        &[
            "loaded false true",
            "ready false true",
            "playing at once true false",
            "playing true false",
            "two loaded true false",
            "two playing true false",
            "stopped false true",
            "destroyed false true",
            "missing nil",
            "nil false Argument 1 missing or nil",
            "table false Unable to cast Array to ContentId",
        ],
    );
}

#[test]
fn a_track_has_no_length_on_the_server_until_it_has_been_stepped() {
    let source = rig(r#"
        local track = humanoid:LoadAnimation(sequence(true))
        print(track.Length)
        frames(3)
        print(track.Length)
    "#);
    expect(&source, 5, &["0", "1"]);
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source("Workspace.ClientScript", &source, None)
        .unwrap();
    assert_eq!(finish(&rt, 5), ["0", "1"]);
}

#[test]
fn a_sequence_cannot_be_registered_as_active_outside_solo_mode() {
    expect(
        r#"
            local provider = game:GetService("KeyframeSequenceProvider")
            print(pcall(provider.RegisterActiveKeyframeSequence, provider, Instance.new("KeyframeSequence")))
        "#,
        0,
        &["false Usage error: RegisterActiveKeyframeSequence can only be used in Solo mode."],
    );
}

#[test]
fn a_keyframe_holds_the_turn_its_packed_quaternion_gives() {
    expect(
        &rig(r#"
            local s = Instance.new("KeyframeSequence")
            s.Loop = true
            for _, time in { 0, 1 } do
                local key = Instance.new("Keyframe")
                key.Time = time
                local top, pose = Instance.new("Pose"), Instance.new("Pose")
                top.Name, pose.Name = "HumanoidRootPart", "LowerTorso"
                pose.CFrame = CFrame.Angles(0.4, 0.3, 0.2)
                top:AddSubPose(pose)
                key:AddPose(top)
                s:AddKeyframe(key)
            end
            local animation = Instance.new("Animation")
            animation.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(s)
            humanoid:LoadAnimation(animation):Play(0)
            frames(3)
            local turn = {}
            for i, x in { joint.Transform:GetComponents() } do
                turn[i] = string.format("%.9g", x)
            end
            print(table.concat(turn, ",", 4))
        "#),
        10,
        &[
            "0.936313152,-0.189726323,0.295502245,0.295696765,0.87986958,-0.372012019,-0.189422995,0.435698807,0.879934967",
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
            "invalid false Argument 1 missing or nil false Unable to cast string to float",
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
        &[
            "false The current thread cannot call 'StepAnimations' (lacking capability PluginOrOpenCloud) 0 0",
        ],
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
            joint.Part0.Anchored = true
            frames(1)
            joint.Part0.Anchored = false
            track.TimePosition = 0.25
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
            local okDict, eDict = pcall(function() animator:ApplyJointVelocities({ motor = joint }) end)
            print("invalid", okNil, eNil, okType, eType, okDict, eDict, okBad, eBad)
        "#),
        1,
        &[
            "default 0.00, 0.00, 0.00",
            "joined 0.00, 0.00, 0.00",
            "detached 25.00, 0.00, 0.00",
            "rotated 5.00, 0.00, -20.00",
            "invalid false Argument 1 missing or nil false motors must be an array. false motors must be an array. false Value at index 1 was not a Motor6D.",
        ],
    );
}

#[test]
fn apply_joint_velocities_takes_a_joint_frame_with_no_rotation_as_unturned() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            local animator = humanoid:FindFirstChildOfClass("Animator")
            track:Play(0, 1, 2)
            joint.Part0.Anchored = true
            frames(1)
            joint.Part0.Anchored = false
            joint.Parent = nil
            local flat = CFrame.new(0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0)
            for _, name in { "C0", "C1" } do
                joint[name] = flat
                local _, _, _, _, up = joint[name]:GetComponents()
                track.TimePosition = 0.25
                joint.Part0.AssemblyLinearVelocity = Vector3.new(5, 0, 0)
                joint.Part1.AssemblyLinearVelocity = Vector3.zero
                animator:ApplyJointVelocities({joint})
                local v = joint.Part1.AssemblyLinearVelocity
                print(name, up ~= up, string.format("%.2f, %.2f, %.2f", v.X, v.Y, v.Z))
                joint[name] = CFrame.identity
            end
        "#),
        1,
        &["C0 true 25.00, 0.00, 0.00", "C1 true 25.00, 0.00, 0.00"],
    );
}

#[test]
fn a_track_that_has_not_moved_gives_only_the_first_parts_velocity() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            local animator = humanoid:FindFirstChildOfClass("Animator")
            track:Play(0, 1, 2)
            track.TimePosition = 0.25
            joint.Parent = nil
            local function apply(label)
                joint.Part0.AssemblyLinearVelocity = Vector3.new(5, 0, 0)
                joint.Part1.AssemblyLinearVelocity = Vector3.new(0, 0, 0)
                animator:ApplyJointVelocities({joint})
                local v = joint.Part1.AssemblyLinearVelocity
                print(label, string.format("%.2f, %.2f, %.2f", v.X, v.Y, v.Z))
            end
            apply("detached")
            joint.Part0.CFrame = CFrame.Angles(0, math.pi / 2, 0)
            apply("rotated")
        "#),
        1,
        &["detached 5.00, 0.00, 0.00", "rotated 5.00, 0.00, 0.00"],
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
            joint.Part0.Anchored = true
            frames(1)
            joint.Part0.Anchored = false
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
            print(#id, id:match("^%x+$") == id, provider:RegisterKeyframeSequence(s) == id)
            print(a.ClassName, a.Name, a ~= b, a.Parent)
            print(#a:GetKeyframes(), a:GetKeyframes()[1].Name, a:GetKeyframes()[1].Time)
            a.Name = "Changed"
            a:GetKeyframes()[1]:Destroy()
            print(b.Name, #b:GetKeyframes(), s.Name, #s:GetKeyframes())
            local extra = Instance.new("Keyframe")
            extra.Time = 1
            s:AddKeyframe(extra)
            print(#s:GetKeyframes(), #provider:GetKeyframeSequenceAsync(id):GetKeyframes())
            print(provider:RegisterKeyframeSequence(s) ~= id)
            s:Destroy()
            local c = provider:GetKeyframeSequenceAsync(id)
            print(c.Name, #c:GetKeyframes())
            b:Destroy()
            print(provider:GetKeyframeSequenceAsync(id).Name)
        "#,
        0,
        &[
            "32 true true",
            "KeyframeSequence Ramp true nil",
            "1 Step 0.5",
            "Ramp 1 Ramp 1",
            "2 1",
            "true",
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
            attempt(string.rep("0", 32))
            local curves = Instance.new("CurveAnimation")
            local curve = game:GetService("AnimationClipProvider"):RegisterAnimationClip(curves)
            print((select(2, pcall(provider.GetKeyframeSequenceAsync, provider, curve)):gsub(curve, "curve")))
            attempt("not a content id")
            attempt({})
            local missing, reason = pcall(function() return provider:GetKeyframeSequenceAsync() end)
            print(missing, reason)
            local s = Instance.new("KeyframeSequence")
            local id = provider:RegisterKeyframeSequence(s)
            print(#provider:RegisterKeyframeSequence(Instance.new("Folder")))
            print(select(2, pcall(function() return provider:RegisterActiveKeyframeSequence(Instance.new("Folder")) end)))
            print(provider:GetKeyframeSequenceAsync(id) ~= provider:GetKeyframeSequenceAsync(id))
        "#,
        0,
        &[
            "false KeyframeSequenceProvider:GetKeyframeSequenceAsync() failed: no KeyframeSequence is registered as rbxtemp://999",
            "false KeyframeSequenceProvider:GetKeyframeSequenceAsync() failed: no KeyframeSequence is registered as 00000000000000000000000000000000",
            "KeyframeSequenceProvider:GetKeyframeSequenceAsync() failed: no KeyframeSequence is registered as curve",
            "false KeyframeSequenceProvider:GetKeyframeSequenceAsync() failed: \"not a content id\" is not an animation content id",
            "false Unable to cast Array to ContentId",
            "false Argument 1 missing or nil",
            "32",
            "Usage error: RegisterActiveKeyframeSequence can only be used in Solo mode.",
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
            print(pcall(p.AdvanceToNextPageAsync, p))
            print(p.IsFinished, #p:GetCurrentPage())
            local q = provider:GetAnimationsAsync(1)
            print(q.ClassName, q.IsFinished, #q:GetCurrentPage())
            print(pcall(function() return provider:GetAnimations() end))
            print(pcall(function() return provider:GetAnimationsAsync("x") end))
            for _, name in { "GetAnimations", "GetAnimationsAsync" } do
                for _, user in { 0, -1, {} } do
                    print(name, pcall(function() return provider[name](provider, user) end))
                end
            end
        "#,
        0,
        &[
            "InventoryPages true true true 0",
            "false No pages to advance to",
            "true 0",
            "InventoryPages true 0",
            "false Argument 1 missing or nil",
            "false Unable to cast string to User",
            "GetAnimations false KeyframeSequenceProvider:GetAnimations userId is not a positive number!",
            "GetAnimations false KeyframeSequenceProvider:GetAnimations userId is not a positive number!",
            "GetAnimations false Unable to cast Array to User",
            "GetAnimationsAsync false KeyframeSequenceProvider:GetAnimations userId is not a positive number!",
            "GetAnimationsAsync false KeyframeSequenceProvider:GetAnimations userId is not a positive number!",
            "GetAnimationsAsync false Unable to cast Array to User",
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
            print(provider:RegisterKeyframeSequence(s))
        "#,
        0,
    );
    let second = run(
        &format!(
            r#"
            local provider = game:GetService("KeyframeSequenceProvider")
            print((pcall(provider.GetKeyframeSequenceAsync, provider, "{}")))
            local s = Instance.new("KeyframeSequence")
            s.Name = "First"
            print(provider:RegisterKeyframeSequence(s))
        "#,
            first[0]
        ),
        0,
    );
    assert_eq!(second, ["false", first[0].as_str()]);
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
fn animation_clip_provider_registers_content_ids() {
    expect(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local function make(name, time, x)
                local s = Instance.new("KeyframeSequence")
                s.Name = name
                local k = Instance.new("Keyframe")
                k.Name = "Step"
                k.Time = time
                local root = Instance.new("Pose")
                root.Name = "HumanoidRootPart"
                local pose = Instance.new("Pose")
                pose.Name = "LowerTorso"
                pose.CFrame = CFrame.new(x, 0, 0)
                root:AddSubPose(pose)
                k:AddPose(root)
                s:AddKeyframe(k)
                return s, k, pose
            end
            local s, k, pose = make("Wave", 0.5, 0)
            local a = provider:RegisterAnimationClip(s)
            local b = provider:RegisterAnimationClip(s)
            local c = provider:RegisterAnimationClip(s:Clone())
            print(#a, a:match("^[0-9a-f]+$") ~= nil, a:find("://", 1, true) == nil, a:match("^%d+$") == nil)
            print(a == b, a == c)
            s.Name = "Other"
            local renamed = provider:RegisterAnimationClip(s)
            s.Name = "Wave"
            k.Time = 1
            local retimed = provider:RegisterAnimationClip(s)
            k.Time = 0.5
            pose.CFrame = CFrame.new(2, 0, 0)
            local moved = provider:RegisterAnimationClip(s)
            pose.CFrame = CFrame.new(0, 0, 0)
            local restored = provider:RegisterAnimationClip(s)
            print(renamed ~= a, retimed ~= a, moved ~= a, retimed ~= moved, restored == a)
        "#,
        0,
        &["32 true true true", "true true", "true true true true true"],
    );
}

#[test]
fn registered_animation_clips_hash_nested_poses_past_the_old_depth_limit() {
    expect(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local function deep(x)
                local s = Instance.new("KeyframeSequence")
                s.Name = "Deep"
                local k = Instance.new("Keyframe")
                k.Time = 1
                local root = Instance.new("Pose")
                root.Name = "HumanoidRootPart"
                local parent = root
                for i = 1, 66 do
                    local pose = Instance.new("Pose")
                    pose.Name = "Pose" .. i
                    if i == 66 then
                        pose.CFrame = CFrame.new(x, 0, 0)
                    end
                    parent:AddSubPose(pose)
                    parent = pose
                end
                k:AddPose(root)
                s:AddKeyframe(k)
                return s, parent
            end
            local first, tip = deep(0)
            local second = deep(5)
            local a = provider:RegisterAnimationClip(first)
            local b = provider:RegisterAnimationClip(second)
            print("distinct", a ~= b, #a == 32, #b == 32)
            print("clone", provider:RegisterAnimationClip(first:Clone()) == a)
            tip.CFrame = CFrame.new(3, 0, 0)
            local changed = provider:RegisterAnimationClip(first)
            tip.CFrame = CFrame.new(0, 0, 0)
            local restored = provider:RegisterAnimationClip(first)
            print("change", changed ~= a, restored == a)
            local other = Instance.new("KeyframeSequence")
            other.Name = "Other"
            local c = provider:RegisterAnimationClip(other)
            print("unrelated", c ~= a, c ~= b)
            local ac = provider:GetAnimationClipAsync(a)
            local bc = provider:GetAnimationClipAsync(b)
            local cc = provider:GetAnimationClipAsync(c)
            ac.Name = "Edited"
            local function tipX(seq)
                local pose = seq:GetKeyframes()[1]:GetPoses()[1]
                while #pose:GetSubPoses() > 0 do
                    pose = pose:GetSubPoses()[1]
                end
                return pose.CFrame.Position.X
            end
            print("copies", ac ~= bc, ac ~= cc, bc ~= cc)
            print("isolated", bc.Name, cc.Name, tipX(ac), tipX(bc))
            first:Destroy()
            second:Destroy()
            other:Destroy()
            ac:Destroy()
            bc:Destroy()
            cc:Destroy()
        "#,
        0,
        &[
            "distinct true true true",
            "clone true",
            "change true true",
            "unrelated true true",
            "copies true true true",
            "isolated Deep Other 0 5",
        ],
    );
}

#[test]
fn animation_clip_provider_shares_registered_readback() {
    expect(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local s = Instance.new("KeyframeSequence")
            s.Name = "A"
            local key = Instance.new("Keyframe")
            key.Time = 1
            s:AddKeyframe(key)
            local original = provider:RegisterAnimationClip(s)
            local clone = s:Clone()
            print("clone", original == provider:RegisterAnimationClip(clone))
            s.Name = "B"
            print("name", original == provider:RegisterAnimationClip(s))
            s.Name = "A"
            key.Time = 2
            local changed = provider:RegisterAnimationClip(s)
            print("change", original == changed)
            key.Time = 1
            print("restore", original == provider:RegisterAnimationClip(s))
            s:Destroy()
            clone:Destroy()
            local a = provider:GetAnimationClipAsync(original)
            local b = provider:GetAnimationClipAsync(original)
            local c = provider:GetAnimationClipAsync(changed)
            print("identity", a == b, a == c, a == s)
            local function inspect(tag, seq)
                local keys = seq:GetKeyframes()
                print(tag, seq.Name, #keys, if keys[1] then keys[1].Time else -1)
            end
            inspect("initial", a)
            inspect("changed", c)
            a.Name = "Edited"
            inspect("sibling", b)
            a:Destroy()
            local d = provider:GetAnimationClipAsync(original)
            print("after", d == a)
            inspect("reread", d)
            inspect("other", c)
            b:Destroy()
            c:Destroy()
            d:Destroy()
        "#,
        0,
        &[
            "clone true",
            "name false",
            "change false",
            "restore true",
            "identity true false false",
            "initial A 1 1",
            "changed A 1 2",
            "sibling Edited 1 1",
            "after true",
            "reread Edited 0 -1",
            "other A 1 2",
        ],
    );
}

#[test]
fn destroyed_registered_animation_clip_stays_readable_after_collection() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local s = Instance.new("KeyframeSequence")
            s.Name = "Kept"
            local k = Instance.new("Keyframe")
            k.Time = 1
            s:AddKeyframe(k)
            shared.id = provider:RegisterAnimationClip(s)
            provider:GetAnimationClipAsync(shared.id):Destroy()
            s:Destroy()
        "#,
        None,
    )
    .unwrap();
    for _ in 0..3 {
        rt.lua().gc_collect().unwrap();
        let end = rt.world().dom.journal().end();
        rt.trim_journal(end);
    }
    rt.run_source(
        "Workspace.Script",
        r#"
            local d = game:GetService("AnimationClipProvider"):GetAnimationClipAsync(shared.id)
            print(d.Name, #d:GetKeyframes())
        "#,
        None,
    )
    .unwrap();
    let out: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["Kept 0"]);
}

#[test]
fn forgetting_a_registered_animation_clip_removes_its_mapping() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local s = Instance.new("KeyframeSequence")
            s.Name = "Forgotten"
            provider:RegisterAnimationClip(s)
        "#,
        None,
    )
    .unwrap();
    let stored = *rt.world().area[AT]
        .animation
        .registered_clips
        .values()
        .next()
        .unwrap();
    assert_eq!(rt.world().area[AT].animation.registered_clips.len(), 1);
    rt.world_mut().area[AT].animation.forget(stored);
    assert!(rt.world().area[AT].animation.registered_clips.is_empty());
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
            attempt("0123456789abcdef0123456789abcdef")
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
            "false AnimationClipProvider:GetAnimationClipAsync() failed: no AnimationClip is registered as 0123456789abcdef0123456789abcdef",
            "false AnimationClipProvider:GetAnimationClipAsync() failed: \"not a content id\" is not an animation content id",
            "false Unable to cast Array to ContentId",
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
            print(pcall(p.AdvanceToNextPageAsync, p))
            print(p.IsFinished, #p:GetCurrentPage())
            local q = provider:GetAnimationsAsync(1)
            print(q.ClassName, q.IsFinished, #q:GetCurrentPage())
            print(pcall(function() return provider:GetAnimations() end))
            print(pcall(function() return provider:GetAnimations(nil) end))
            print(pcall(function() return provider:GetAnimations(0) end))
            print(pcall(function() return provider:GetAnimations(-1) end))
            print(pcall(function() return provider:GetAnimations({}) end))
            print(pcall(function() return provider:GetAnimationsAsync(0) end))
            print(pcall(function() return provider:GetAnimationsAsync(-1) end))
            print(pcall(function() return provider:GetAnimationsAsync({}) end))
            print(pcall(function() return provider:GetAnimationsAsync("x") end))
        "#,
        0,
        &[
            "InventoryPages true true true 0",
            "false No pages to advance to",
            "true 0",
            "InventoryPages true 0",
            "false Argument 1 missing or nil",
            "false Argument 1 missing or nil",
            "false AnimationClipProvider:GetAnimations userId is not a positive number!",
            "false AnimationClipProvider:GetAnimations userId is not a positive number!",
            "false Unable to cast Array to User",
            "false AnimationClipProvider:GetAnimations userId is not a positive number!",
            "false AnimationClipProvider:GetAnimations userId is not a positive number!",
            "false Unable to cast Array to User",
            "false Unable to cast string to User",
        ],
    );
}

#[test]
fn register_active_animation_clip_reports_measured_solo_rejection() {
    expect(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local s = Instance.new("KeyframeSequence")
            local first = provider:RegisterAnimationClip(s)
            local ok, err = pcall(function() return provider:RegisterActiveAnimationClip(s) end)
            print(ok, err)
            print(pcall(function() return provider:RegisterActiveAnimationClip(s) end))
            print(pcall(function() return provider:RegisterActiveAnimationClip() end))
            print(pcall(function() return provider:RegisterActiveAnimationClip(Instance.new("Part")) end))
            local second = provider:RegisterAnimationClip(s)
            print(first == second, #first, first:match("^[0-9a-f]+$") ~= nil, first:find("://", 1, true) == nil)
        "#,
        0,
        &[
            "false Usage error: RegisterActiveKeyframeSequence can only be used in Solo mode.",
            "false Usage error: RegisterActiveKeyframeSequence can only be used in Solo mode.",
            "false Argument 1 missing or nil",
            "false Unable to cast value to Object",
            "true 32 true true",
        ],
    );
}

#[test]
fn registered_animation_clips_are_independent_per_runtime() {
    let first = run(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local s = Instance.new("KeyframeSequence")
            s.Name = "Shared"
            local k = Instance.new("Keyframe")
            k.Time = 1
            s:AddKeyframe(k)
            local id = provider:RegisterAnimationClip(s)
            local clip = provider:GetAnimationClipAsync(id)
            clip.Name = "Edited"
            print(id, clip.Name)
        "#,
        0,
    );
    let id = first[0].split(' ').next().unwrap();
    let second = run(
        &format!(
            r#"
                local provider = game:GetService("AnimationClipProvider")
                local ok = pcall(function() return provider:GetAnimationClipAsync("{id}") end)
                local s = Instance.new("KeyframeSequence")
                s.Name = "Shared"
                local k = Instance.new("Keyframe")
                k.Time = 1
                s:AddKeyframe(k)
                local same = provider:RegisterAnimationClip(s)
                local clip = provider:GetAnimationClipAsync(same)
                local other = Instance.new("KeyframeSequence")
                other.Name = "Other"
                local oid = provider:RegisterAnimationClip(other)
                print(ok, same == "{id}", clip.Name, oid ~= same, provider:GetAnimationClipAsync(oid).Name)
            "#
        ),
        0,
    );
    assert_eq!(first, [format!("{id} Edited")]);
    assert_eq!(second, ["false true Shared true Other"]);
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
        "#),
        70,
        &["1 true 5", "5"],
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
fn get_clip_evaluator_reports_measured_rejection_and_unresolved_support() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local s = Instance.new("KeyframeSequence")
            local k = Instance.new("Keyframe")
            k.Time = 1
            s:AddKeyframe(k)
            local registered = provider:RegisterAnimationClip(s)
            local function attempt(label, id)
                local ok, result = pcall(function()
                    return provider:GetClipEvaluatorAsync(id)
                end)
                print(label, ok, result)
            end
            attempt("registered", registered)
            attempt("asset", "rbxassetid://42")
            attempt("malformed", "not a content id")
            attempt("table", {})
            attempt("number", 42)
            print("missing", pcall(function()
                return provider:GetClipEvaluatorAsync()
            end))
            print("nil", pcall(function()
                return provider:GetClipEvaluatorAsync(nil)
            end))
        "#,
        None,
    )
    .unwrap();
    assert!(rt.take_asset_requests().is_empty());
    let out: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "registered false AnimationClipProvider:GetClipEvaluatorAsync is not currently enabled",
            "asset false AnimationClipProvider:GetClipEvaluatorAsync is not implemented in Rook yet",
            "malformed false AnimationClipProvider:GetClipEvaluatorAsync is not currently enabled",
            "table false Unable to cast Array to ContentId",
            "number false Unable to cast double to ContentId",
            "missing false Argument 1 missing or nil",
            "nil false Argument 1 missing or nil",
        ]
    );
}

#[test]
fn get_clip_evaluator_argument_fallbacks_follow_measured_studio() {
    expect(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local sequence = Instance.new("KeyframeSequence")
            local registered = provider:RegisterAnimationClip(sequence)
            local function attempt(label, callback)
                print(label, pcall(callback))
            end
            attempt("registered", function() return provider:GetClipEvaluatorAsync(registered) end)
            attempt("missing", function() return provider:GetClipEvaluatorAsync() end)
            attempt("nil", function() return provider:GetClipEvaluatorAsync(nil) end)
            attempt("table", function() return provider:GetClipEvaluatorAsync({}) end)
            attempt("malformed", function() return provider:GetClipEvaluatorAsync("not a content id") end)
            attempt("empty", function() return provider:GetClipEvaluatorAsync("") end)
            attempt("number", function() return provider:GetClipEvaluatorAsync(42) end)
            attempt("asset", function() return provider:GetClipEvaluatorAsync("rbxassetid://42") end)
        "#,
        0,
        &[
            "registered false AnimationClipProvider:GetClipEvaluatorAsync is not currently enabled",
            "missing false Argument 1 missing or nil",
            "nil false Argument 1 missing or nil",
            "table false Unable to cast Array to ContentId",
            "malformed false AnimationClipProvider:GetClipEvaluatorAsync is not currently enabled",
            "empty false AnimationClipProvider:GetClipEvaluatorAsync is not currently enabled",
            "number false Unable to cast double to ContentId",
            "asset false AnimationClipProvider:GetClipEvaluatorAsync is not implemented in Rook yet",
        ],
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

#[test]
fn get_playing_animation_tracks_core_script_is_denied_to_game_scripts() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            local animator = humanoid:FindFirstChildOfClass("Animator")
            track:Play(0)
            local ok, err = pcall(function()
                return animator:GetPlayingAnimationTracksCoreScript()
            end)
            print(ok, err, #animator:GetPlayingAnimationTracks())
        "#),
        1,
        &[
            "false The current thread cannot call 'GetPlayingAnimationTracksCoreScript' (lacking capability RobloxScript) 1",
        ],
    );
}

#[test]
fn get_playing_animation_tracks_core_script_enumerates_tracks_for_core_identity() {
    let out = run_core(
        &rig(r#"
            local first = humanoid:LoadAnimation(sequence(true))
            local second = humanoid:LoadAnimation(sequence(true))
            local animator = humanoid:FindFirstChildOfClass("Animator")
            local function tracks()
                local list = animator:GetPlayingAnimationTracksCoreScript()
                return #list, list[1], list[2]
            end
            print("empty", (tracks()))
            first:Play(0)
            second:Play(0)
            local count, a, b = tracks()
            print("playing", count, a == first, b == second)
            second:Stop(0.1)
            local fading, _, fadingSecond = tracks()
            print("fading", fading, second.IsPlaying, fadingSecond == second)
            frames(3)
            print("mid-fade", (tracks()))
            frames(8)
            local ended, remaining = tracks()
            print("ended", ended, remaining == first, second.IsPlaying)
            first:Destroy()
            print("destroyed", (tracks()))
        "#),
        20,
    );
    assert_eq!(
        out,
        [
            "empty 0",
            "playing 2 true true",
            "fading 2 false true",
            "mid-fade 2",
            "ended 1 true false",
            "destroyed 1",
        ]
    );
}

#[test]
fn the_server_reads_no_length_the_frame_a_registered_clip_is_first_loaded() {
    let source = rig(r#"
        local animation = sequence(true)
        frames(3)
        local track = humanoid:LoadAnimation(animation)
        print(track.Length)
        track:Play()
        print(track.Length)
        frames(1)
        print(track.Length, humanoid:LoadAnimation(animation).Length)
    "#);
    expect(&source, 8, &["0", "0", "1 1"]);
}

#[test]
fn fetching_a_registered_clip_gives_a_client_its_length_at_once() {
    let source = rig(r#"
        local animation = sequence(true)
        game:GetService("KeyframeSequenceProvider"):GetKeyframeSequenceAsync(animation.AnimationId)
        print(humanoid:LoadAnimation(animation).Length)
    "#);
    expect(&source, 5, &["0"]);
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source("Workspace.ClientScript", &source, None)
        .unwrap();
    assert_eq!(finish(&rt, 5), ["1"]);
}

#[test]
fn a_clip_registered_this_frame_has_no_length_until_the_next_unless_played() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Test",
        r#"
        local model = Instance.new("Model")
        local animator = Instance.new("Animator", Instance.new("Humanoid", model))
        model.Parent = workspace
        local function animation(length)
            local sequence = Instance.new("KeyframeSequence")
            for _, time in { 0, length } do
                local key = Instance.new("Keyframe", sequence)
                key.Time = time
                Instance.new("Pose", key).Name = "UpperTorso"
            end
            local object = Instance.new("Animation")
            object.AnimationId = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(sequence)
            return object
        end
        local first = animation(1)
        local idle = animator:LoadAnimation(first)
        print(idle.Length)
        task.wait()
        print(idle.Length, animator:LoadAnimation(first).Length)
        local played = animator:LoadAnimation(animation(1.5))
        played:Play(0)
        print(played.Length)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 5), ["0", "1 1", "1.5"]);
}

#[test]
fn track_target_members_check_their_arguments_then_refuse_as_studio_does() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true))
            local function say(name, ...)
                print(select(2, pcall(track[name], track, ...)))
            end
            say("GetTargetNames")
            say("GetTargetInstance", "Arm")
            say("GetTargetInstance", 5)
            say("GetTargetInstance", {})
            say("GetTargetInstance")
            say("SetTargetInstance", "Arm", torso)
            say("SetTargetInstance", "Arm", nil)
            say("SetTargetInstance", "Arm", "Spare")
            say("SetTargetInstance", "Arm")
            say("SetTargetInstance")
        "#),
        1,
        &[
            "AnimationTrack:GetTargetNames is not available yet!",
            "AnimationTrack:GetTargetInstance is not available yet!",
            "AnimationTrack:GetTargetInstance is not available yet!",
            "AnimationTrack:GetTargetInstance is not available yet!",
            "Argument 1 missing or nil",
            "AnimationTrack:SetTargetInstance is not available yet!",
            "AnimationTrack:SetTargetInstance is not available yet!",
            "Unable to cast value to Object",
            "Argument 2 missing or nil",
            "Argument 1 missing or nil",
        ],
    );
}

#[test]
fn load_animation_checks_its_argument_before_its_holder_as_in_studio() {
    expect(
        r#"
            for _, class in { "Animator", "AnimationController", "Humanoid" } do
                local holder = Instance.new(class)
                print(select(2, pcall(holder.LoadAnimation, holder)))
                print(select(2, pcall(holder.LoadAnimation, holder, newproxy())))
            end
            local provider = game:GetService("KeyframeSequenceProvider")
            print(select(2, pcall(provider.RegisterActiveKeyframeSequence, provider, newproxy())))
        "#,
        1,
        &[
            "Argument 1 missing or nil",
            "LoadAnimation requires an Animation object",
            "Argument 1 missing or nil",
            "LoadAnimation requires an Animation object",
            "Argument 1 missing or nil",
            "LoadAnimation requires an Animation object",
            "Usage error: RegisterActiveKeyframeSequence can only be used in Solo mode.",
        ],
    );
}

#[test]
fn a_marker_signal_is_named_after_its_marker() {
    expect(
        r#"
            local animator = Instance.new("Animator")
            local animation = Instance.new("Animation")
            animation.AnimationId = "rbxassetid://0"
            local track = animator:LoadAnimation(animation)
            print(tostring(track:GetMarkerReachedSignal("hit")))
            print(tostring(track:GetMarkerReachedSignal(newproxy())))
        "#,
        1,
        &["Signal hitReached", "Signal nilReached"],
    );
}

#[test]
fn a_track_with_no_length_keeps_a_written_time_position() {
    expect(
        r#"
            local provider = game:GetService("AnimationClipProvider")
            local sequence = Instance.new("KeyframeSequence")
            Instance.new("Keyframe", sequence)
            local registered = Instance.new("Animation")
            registered.AnimationId = provider:RegisterAnimationClip(sequence)
            local animator = Instance.new("Animator")
            local absent = Instance.new("Animation")
            absent.AnimationId = "rbxassetid://0"
            for _, animation in { absent, registered } do
                local track = animator:LoadAnimation(animation)
                track.TimePosition = 1
                print(track.TimePosition)
            end
        "#,
        1,
        &["1", "1"],
    );
}

#[test]
fn tween_create_counts_its_arguments_before_reading_them() {
    expect(
        r#"
            local tweens = game:GetService("TweenService")
            print(select(2, pcall(tweens.Create, tweens, newproxy())))
        "#,
        1,
        &["Argument 2 missing or nil"],
    );
}

#[test]
fn a_clip_still_loading_refuses_keyframe_times_as_an_invalid_format() {
    expect(
        &rig(r#"
            local track = humanoid:LoadAnimation(sequence(true, true))
            print(select(2, pcall(track.GetTimeOfKeyframe, track, "Nope")))
            task.wait()
            print(select(2, pcall(track.GetTimeOfKeyframe, track, "Nope")))
        "#),
        5,
        &[
            "Invalid operation for this animation format.",
            "Could not find a keyframe by that name!",
        ],
    );
}

#[test]
fn registering_no_instance_as_a_keyframe_sequence_gives_studios_id() {
    expect(
        r#"
            local provider = game:GetService("KeyframeSequenceProvider")
            print(provider:RegisterKeyframeSequence(newproxy()))
            print(select(2, pcall(provider.RegisterKeyframeSequence, provider)))
        "#,
        1,
        &[
            "8e136ca3d52a9fe1f9aae9ad345b1595",
            "Argument 1 missing or nil",
        ],
    );
}

#[test]
fn load_animation_refuses_an_asset_id_as_studio_does() {
    let empty = "LoadAnimation requires the asset id to not be empty";
    let unknown = "Invalid animation id '<error: unknown AssetId protocol>': ";
    let rows = [
        ("", empty, empty),
        (" ", unknown, "loaded"),
        ("banana", unknown, "loaded"),
        ("rbxassetid://0", "loaded", "loaded"),
    ];
    for (id, inside, outside) in rows {
        expect(
            &format!(
                r#"
                local humanoid = Instance.new("Humanoid", workspace)
                local animator = Instance.new("Animator", humanoid)
                local controller = Instance.new("AnimationController", workspace)
                local animation = Instance.new("Animation")
                animation.AnimationId = "{id}"
                for _, holder in {{ humanoid, animator, controller, Instance.new("Animator") }} do
                    local ok, got = pcall(function() return holder:LoadAnimation(animation) end)
                    print(ok and "loaded" or (string.gsub(got, "^[^\n]-:%d+: ", "")))
                end
                "#
            ),
            1,
            &[inside, inside, inside, outside],
        );
    }
}
