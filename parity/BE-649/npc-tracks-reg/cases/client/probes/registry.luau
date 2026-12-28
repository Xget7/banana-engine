--! client
--! with server
local Players = game:GetService("Players")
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
local function read(id)
	local ok, got = pcall(function()
		return game:GetService("KeyframeSequenceProvider"):GetKeyframeSequenceAsync(id)
	end)
	if not ok then return "error" end
	return `{got.ClassName} {#got:GetKeyframes()} loop {got.Loop} {got.Priority.Name}`
end
local remote = game:GetService("ReplicatedStorage"):WaitForChild("Back", 30)
local character = Players.LocalPlayer.Character or Players.LocalPlayer.CharacterAdded:Wait()
local own = character:WaitForChild("Humanoid"):WaitForChild("Animator")
local function on(name)
	while workspace:GetAttribute("Step") ~= name do workspace:GetAttributeChangedSignal("Step"):Wait() end
end
on("quiet")
local id = workspace:GetAttribute("Quiet")
local t = load(own, id)
task.wait(1)
log("BE-647 client length of server id", r(t.Length), "read", read(id))
local back = clip(true, 0.5)
remote:FireServer("quiet", back)
on("mine")
local mine = clip(true, 1)
remote:FireServer("mine", mine)
task.wait(0.5)
local m = load(own, mine)
m.Stopped:Connect(function() log("BE-647 client mine stopped") end)
m:Play(0)
local function state(label)
	task.wait(0.7)
	log("BE-647 client", label, m.IsPlaying, r(m.Speed), r(m.WeightTarget))
end
on("faster")
state("after AdjustSpeed")
on("lighter")
state("after AdjustWeight")
on("stopped")
state("after Stop")
while not workspace:GetAttribute("Report") do workspace:GetAttributeChangedSignal("Report"):Wait() end
for line in string.gmatch(workspace:GetAttribute("Report"), "[^\n]+") do
	log("BE-647", line)
end
log("done")
