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
local done, early = rig("Done"), rig("Fading")
local id = clip(true, 1)
task.wait(5)
for _, npc in { done, early } do
	load(npc.Humanoid.Animator, id):Play(4, 0.8)
	npc.Parent = storage
end
task.wait(6)
done.Parent = workspace
task.wait(3)
load(early.Humanoid.Animator, id):Play(8, 0.8)
task.wait(2)
early.Parent = workspace
task.wait(8)
log("done")
