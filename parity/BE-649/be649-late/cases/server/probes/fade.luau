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
local Players = game:GetService("Players")
local storage = game:GetService("ServerStorage")
local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
local function rig(name)
	local npc = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	npc.Name = name
	npc.HumanoidRootPart.Anchored = true
	npc.Parent = workspace
	return npc
end
local names = { "Same", "Other", "First", "Second", "Both" }
local rigs = {}
for _, name in names do rigs[name] = rig(name) end
local one, two = clip(true, 1), clip(true, 0.5)
task.wait(4)
local first, second = {}, {}
for name, npc in rigs do
	first[name] = load(npc.Humanoid.Animator, one)
	first[name]:Play(0, 0.8)
end
task.wait(1)
for name, npc in rigs do
	second[name] = load(npc.Humanoid.Animator, if name == "Other" then two else one)
	second[name]:Play(0, 0.6)
end
task.wait(1)
first.First:Stop(0)
second.Second:Stop(0)
first.Both:AdjustWeight(0.4, 0)
task.wait(8)
log("done")
