//! Animators through the Lua API, on rigs and KeyframeSequences the
//! scripts build, registered with KeyframeSequenceProvider so nothing is
//! downloaded.

use super::*;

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
            print(#animator:GetPlayingAnimationTracks())
        "#),
        1,
        &["animator true", "humanoid true", "1 1", "0"],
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
