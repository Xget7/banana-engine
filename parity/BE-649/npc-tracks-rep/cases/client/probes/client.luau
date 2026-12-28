--! client
--! with server
local function clip(looped, turn, priority)
	local sequence = Instance.new("KeyframeSequence")
	sequence.Loop = looped
	sequence.Priority = priority or Enum.AnimationPriority.Core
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
local function r(v)
	return string.format("%.1f", v + 0)
end
local function state(t)
	return `{t.Name} playing {t.IsPlaying} w {r(t.WeightCurrent)}>{r(t.WeightTarget)} speed {r(t.Speed)} at {if t.Speed == 0 then r(t.TimePosition) else "-"} length {r(t.Length)} looped {t.Looped} {t.Priority.Name}`
end
local function tracks(animator)
	local out = {}
	for _, t in animator:GetPlayingAnimationTracks() do
		table.insert(out, state(t))
	end
	table.sort(out)
	return `{#out} [{table.concat(out, " | ")}]`
end
local function listen(label, animator)
	animator.AnimationPlayed:Connect(function(t)
		log("BE-647", label, "played", t.Name, t.Animation and t.Animation.Name, t.Animation and t.Animation.AnimationId ~= "", t.Animation and t.Animation.Parent == nil, r(t.TimePosition), r(t.Speed), t.Priority.Name, t.Looped)
		t.Stopped:Connect(function() log("BE-647", label, "stopped") end)
		t.Ended:Connect(function() log("BE-647", label, "ended") end)
		local loops = 0
		t.DidLoop:Connect(function()
			loops += 1
			if loops == 1 then log("BE-647", label, "looped once") end
		end)
		local keys = 0
		t.KeyframeReached:Connect(function(k)
			keys += 1
			if keys == 1 then log("BE-647", label, "keyframe", k) end
		end)
		local markers = 0
		t:GetMarkerReachedSignal("Mark"):Connect(function(value)
			markers += 1
			if markers == 1 then log("BE-647", label, "marker", value) end
		end)
	end)
end
local function moving(animator)
	local model = animator:FindFirstAncestorOfClass("Model")
	local joint = model and model:FindFirstChild("LowerTorso") and model.LowerTorso:FindFirstChild("Root")
	if not joint then return "none" end
	local low, high = math.huge, -math.huge
	for _ = 1, 12 do
		local _, y = joint.Transform:ToEulerAnglesXYZ()
		low, high = math.min(low, y), math.max(high, y)
		task.wait(0.03)
	end
	return high - low > 0.05
end
local function at(name, delay, label, animator)
	while workspace:GetAttribute("Step") ~= name do
		workspace:GetAttributeChangedSignal("Step"):Wait()
	end
	task.wait(delay)
	log("BE-647", label, name, tracks(animator), "moving", moving(animator))
end
local Players = game:GetService("Players")
local character = Players.LocalPlayer.Character or Players.LocalPlayer.CharacterAdded:Wait()
local own = character:WaitForChild("Humanoid"):WaitForChild("Animator")
local id = clip(true, 1)
local function walk(animator)
	local animation = Instance.new("Animation")
	animation.AnimationId = id
	local t = animator:LoadAnimation(animation)
	t.Priority = Enum.AnimationPriority.Action
	t:Play()
	return t
end
local function on(name)
	while workspace:GetAttribute("Step") ~= name do workspace:GetAttributeChangedSignal("Step"):Wait() end
end
local free = workspace:WaitForChild("FreeNpc", 30):WaitForChild("Humanoid"):WaitForChild("Animator")
local owned = workspace:WaitForChild("OwnedNpc", 30):WaitForChild("Humanoid"):WaitForChild("Animator")
on("play")
local mine = walk(own)
local a, b = walk(free), walk(owned)
on("adjust")
mine:AdjustSpeed(0.5)
mine:AdjustWeight(0.4, 0.1)
on("stop")
mine:Stop()
a:Stop()
b:Stop()
on("remade")
task.wait(0.5)
local made = character.Humanoid:FindFirstChildOfClass("Animator")
walk(made)
on("selfmade")
local controller = character:WaitForChild("ClientMade")
local animator = Instance.new("Animator", controller)
walk(animator)
while not workspace:GetAttribute("Report") do workspace:GetAttributeChangedSignal("Report"):Wait() end
for line in string.gmatch(workspace:GetAttribute("Report"), "[^\n]+") do
	log(line)
end
log("done")
