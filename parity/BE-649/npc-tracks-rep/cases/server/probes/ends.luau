--! server
--! player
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
local Players = game:GetService("Players")
local function rig(name, x)
	local npc = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	npc.Name = name
	npc.HumanoidRootPart.Anchored = true
	npc:PivotTo(CFrame.new(x, 8, 20))
	return npc
end
local function walk(animator, id)
	local animation = Instance.new("Animation")
	animation.Name = "Named"
	animation.AnimationId = id or clip(true, 1)
	return animator:LoadAnimation(animation)
end
local function step(name, seconds)
	workspace:SetAttribute("Step", name)
	task.wait(seconds or 1.5)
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
local npc = rig("EndNpc", 20)
npc.Parent = workspace
local animator = npc.Humanoid.Animator
local bare = rig("BareNpc", 30)
bare.Humanoid:Destroy()
local controller = Instance.new("AnimationController", bare)
local second = Instance.new("Animator", controller)
bare.Parent = workspace
local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
local character = player.Character or player.CharacterAdded:Wait()
task.wait(5)
local one = walk(animator, clip(false, 1))
one:Play()
step("short", 0.4)
local two = walk(animator, clip(true, 0.5))
two.Priority = Enum.AnimationPriority.Action
two:Play()
step("two", 3)
local three = walk(second)
three:Play()
step("controller", 1.5)
three:Stop(0)
step("instant", 1)
three:Play()
three:Stop()
step("blink", 1)
log("done")
