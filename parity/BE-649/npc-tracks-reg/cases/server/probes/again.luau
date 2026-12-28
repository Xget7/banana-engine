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
local function events(label, t)
	t.Stopped:Connect(function() log("BE-647", label, "stopped") end)
	t.DidLoop:Connect(function() log("BE-647", label, "looped") end)
	t.Ended:Connect(function() log("BE-647", label, "ended") end)
end
local Players = game:GetService("Players")
local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
local npc = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
npc.Name = "Again"
npc.HumanoidRootPart.Anchored = true
npc.Parent = workspace
local animator = npc.Humanoid.Animator
task.wait(5)
local a = load(animator, clip(true, 1))
for _ = 1, 2 do
	a:Play()
	task.wait(1.5)
	a:Stop()
	task.wait(1)
end
local once = load(animator, clip(false, 0.5))
task.wait(0.5)
events("own", once)
once:Play()
task.wait(3)
once:Play()
task.wait(3)
log("done")
