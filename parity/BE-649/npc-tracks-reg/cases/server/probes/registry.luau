--! server
--! player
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
local rows = {}
local function note(...)
	local words = {}
	for _, word in { ... } do table.insert(words, tostring(word)) end
	table.insert(rows, table.concat(words, " "))
end
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local remote = Instance.new("RemoteEvent")
remote.Name = "Back"
remote.Parent = ReplicatedStorage
local sent = {}
remote.OnServerEvent:Connect(function(_, key, value)
	sent[key] = value
end)
local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
local character = player.Character or player.CharacterAdded:Wait()
local own = character:WaitForChild("Humanoid"):WaitForChild("Animator")
local theirs
own.AnimationPlayed:Connect(function(t)
	if t.Animation and sent.mine == t.Animation.AnimationId then
		theirs = t
		t.Stopped:Connect(function() note("server theirs stopped") end)
	end
end)
task.wait(5)
local quiet = clip(true, 1)
workspace:SetAttribute("Quiet", quiet)
workspace:SetAttribute("Step", "quiet")
task.wait(3)
while not sent.quiet do task.wait() end
task.wait(1)
note("server length of client id", sent.quiet and r(load(own, sent.quiet).Length))
task.wait(0.5)
local late = load(own, sent.quiet)
task.wait(0.5)
note("server later length of client id", r(late.Length), "read", read(sent.quiet))
workspace:SetAttribute("Step", "mine")
task.wait(3)
if theirs then
	note("server theirs", theirs.IsPlaying, r(theirs.Speed), r(theirs.Length), theirs.Looped, theirs.Priority.Name)
	theirs:AdjustSpeed(3)
	workspace:SetAttribute("Step", "faster")
	task.wait(1.5)
	note("server theirs after AdjustSpeed", theirs.IsPlaying, r(theirs.Speed))
	theirs:AdjustWeight(0.3, 0)
	workspace:SetAttribute("Step", "lighter")
	task.wait(1.5)
	theirs:Stop(0)
	workspace:SetAttribute("Step", "stopped")
	task.wait(1.5)
	note("server theirs after Stop", theirs.IsPlaying)
else
	note("server theirs none")
	workspace:SetAttribute("Step", "stopped")
end
workspace:SetAttribute("Report", table.concat(rows, "\n"))
task.wait(1)
log("done")
