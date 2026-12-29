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
local names = { "Same", "Other", "First", "Second", "Both" }
local seen = {}
for _, name in names do
	local animator = workspace:WaitForChild(name, 10):WaitForChild("Humanoid"):WaitForChild("Animator")
	seen[name] = {}
	animator.AnimationPlayed:Connect(function(t)
		local n = #seen[name] + 1
		seen[name][n] = "played"
		t.Stopped:Connect(function() seen[name][n] ..= " stopped" end)
	end)
end
task.wait(8)
for _, name in names do
	local out = {}
	for _, t in workspace[name].Humanoid.Animator:GetPlayingAnimationTracks() do
		table.insert(out, `{r(t.WeightCurrent)}>{r(t.WeightTarget)}`)
	end
	table.sort(out)
	log("BE-649 late", name, table.concat(out, " "), "|", table.concat(seen[name], ", "))
end
log("done")
