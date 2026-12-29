--! server
--! player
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
local character = player.Character or player.CharacterAdded:Wait()
local heard = 0
character:WaitForChild("Humanoid"):WaitForChild("Animator").AnimationPlayed:Connect(function(t)
	if t.WeightTarget < 0.95 then heard += 1 end
end)
local rigs = {}
for _, name in { "Away", "Quick" } do
	local npc = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	npc.Name = name
	npc.HumanoidRootPart.Anchored = true
	npc.Parent = workspace
	rigs[name] = npc
end
local id = clip(true, 1)
local away, quick = load(rigs.Away.Humanoid.Animator, id), load(rigs.Quick.Humanoid.Animator, id)
task.wait(5)
rigs.Away.Parent = nil
rigs.Quick.Parent = storage
task.wait(1)
away:Play(0, 0.8)
quick:Play(0, 0.8)
rigs.Quick.Parent = workspace
task.wait(1)
rigs.Away.Parent = workspace
task.wait(3)
local out = {}
for _, t in character.Humanoid.Animator:GetPlayingAnimationTracks() do
	if t.WeightTarget < 0.95 then table.insert(out, string.format("%.1f", t.WeightTarget)) end
end
table.sort(out)
workspace:SetAttribute("Own", table.concat(out, " ") .. " played " .. heard)
task.wait(3)
log("done")
