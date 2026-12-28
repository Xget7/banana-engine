--! server
--! player
local function r(v)
	return string.format("%.1f", v + 0)
end
local function clip(looped, turn)
	local sequence = Instance.new("KeyframeSequence")
	sequence.Loop = looped
	sequence.Priority = Enum.AnimationPriority.Action
	for i, time in { 0, 0.5, 1 } do
		local frame = Instance.new("Keyframe")
		frame.Time = time
		frame.Name = ({ "Keyframe", "Mid", "Keyframe" })[i]
		if i == 2 then
			local mark = Instance.new("KeyframeMarker")
			mark.Name = "Mark"
			mark.Value = "half"
			frame:AddMarker(mark)
		end
		local root = Instance.new("Pose")
		root.Name = "HumanoidRootPart"
		local lower = Instance.new("Pose")
		lower.Name = "LowerTorso"
		lower.CFrame = CFrame.Angles(0, turn * (i % 2), 0)
		root:AddSubPose(lower)
		frame:AddPose(root)
		sequence:AddKeyframe(frame)
	end
	return game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(sequence)
end
local function load(animator, id)
	local animation = Instance.new("Animation")
	animation.AnimationId = id
	return animator:LoadAnimation(animation)
end
local function show(label, t)
	log("BE-647", label, t.Looped, t.Priority.Name, r(t.Length), t.IsPlaying)
end
local function probe(animator, side)
	local a = load(animator, clip(true, 1))
	show(side .. " loaded", a)
	a:Play()
	show(side .. " playing", a)
	task.wait()
	show(side .. " next", a)
	task.wait(0.5)
	show(side .. " later", a)
	local b = load(animator, clip(false, 0.7))
	b.Looped = true
	b.Priority = Enum.AnimationPriority.Movement
	show(side .. " written", b)
	animator.AnimationPlayed:Once(function(t)
		show(side .. " heard", t)
	end)
	b:Play()
	task.wait(0.5)
	show(side .. " written later", b)
end
local function held(animator, side)
	for _, priority in { Enum.AnimationPriority.Movement, Enum.AnimationPriority.Idle, Enum.AnimationPriority.Action3 } do
		local sequence = Instance.new("KeyframeSequence")
		sequence.Priority = priority
		local frame = Instance.new("Keyframe")
		frame.Time = 1
		sequence:AddKeyframe(frame)
		local t = load(animator, game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(sequence))
		show(`{side} fresh {priority.Name}`, t)
		t:Play()
		show(`{side} fresh playing {priority.Name}`, t)
		task.wait(0.5)
		show(`{side} fresh later {priority.Name}`, t)
		t:Stop(0)
	end
	local missing = load(animator, "rbxassetid://1")
	show(side .. " missing", missing)
	task.wait(1)
	show(side .. " missing later", missing)
end
local Players = game:GetService("Players")
local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
local npc = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
npc.HumanoidRootPart.Anchored = true
npc.Parent = workspace
probe(npc.Humanoid.Animator, "server")
held(npc.Humanoid.Animator, "server")
log("done")
