--! client
--! with server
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
local animator = workspace:WaitForChild("Again", 30):WaitForChild("Humanoid"):WaitForChild("Animator")
local seen = {}
animator.AnimationPlayed:Connect(function(t)
	local known = table.find(seen, t)
	if not known then
		table.insert(seen, t)
		events(`track{#seen}`, t)
	end
	log("BE-647 played", known or #seen, "new", not known, t.Looped, t.Priority.Name)
end)
task.wait(16)
log("done")
