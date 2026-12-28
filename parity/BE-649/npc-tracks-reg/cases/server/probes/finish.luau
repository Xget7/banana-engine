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
local npc = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
npc.HumanoidRootPart.Anchored = true
npc.Parent = workspace
local animator = npc.Humanoid.Animator
local id = clip(false, 0.5)
local warm = load(animator, id)
warm:Play()
task.wait(2)
local function ran(label, start)
	local t = load(animator, id)
	local seen = {}
	t.Stopped:Connect(function() table.insert(seen, "stopped") end)
	t.DidLoop:Connect(function() table.insert(seen, "looped") end)
	t.Ended:Connect(function() table.insert(seen, "ended") end)
	start(t)
	task.wait(2)
	log("BE-647", label, table.concat(seen, " "))
end
for _, fade in { 0, 0.1, 0.5 } do
	for _, speed in { 1, 2, 4, 8 } do
		ran(`fade {fade} speed {speed}`, function(t) t:Play(fade, 1, speed) end)
	end
end
ran("adjusted 4", function(t) t:Play(0) t:AdjustSpeed(4) end)
ran("sought", function(t) t:Play(0) t.TimePosition = 0.9 end)
log("done")
