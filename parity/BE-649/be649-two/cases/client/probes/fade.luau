--! client
--! with server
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
local player = game:GetService("Players").LocalPlayer
local character = player.Character or player.CharacterAdded:Wait()
local animator = character:WaitForChild("Humanoid"):WaitForChild("Animator")
task.wait(5)
local id = clip(true, 1)
load(animator, id):Play(0, 0.8)
task.wait(1)
load(animator, id):Play(0, 0.6)
local began = os.clock()
while not workspace:GetAttribute("Own") and os.clock() - began < 20 do task.wait() end
log("BE-649 own", workspace:GetAttribute("Own"))
for _, name in { "Away", "Quick" } do
	local out = {}
	for _, t in workspace:WaitForChild(name, 10):WaitForChild("Humanoid"):WaitForChild("Animator"):GetPlayingAnimationTracks() do
		table.insert(out, string.format("%.1f", t.WeightTarget))
	end
	log("BE-649 rig", name, table.concat(out, " "), #out)
end
log("done")
