local provider = game:GetService("AnimationClipProvider")
local sequence = Instance.new("KeyframeSequence")
sequence.Name = "EvaluatorProbe"
sequence.Loop = false

local function addKey(time, x)
	local key = Instance.new("Keyframe")
	key.Name = "Key" .. tostring(time)
	key.Time = time
	local root = Instance.new("Pose")
	root.Name = "HumanoidRootPart"
	local joint = Instance.new("Pose")
	joint.Name = "LowerTorso"
	joint.CFrame = CFrame.new(x, 0, 0)
	root:AddSubPose(joint)
	key:AddPose(root)
	sequence:AddKeyframe(key)
end

addKey(0, 0)
addKey(1, 2)

local registered = provider:RegisterAnimationClip(sequence)
local active = provider:RegisterActiveAnimationClip(sequence)
log("ids", registered, active)

local function probe(label, id)
	local ok, result = pcall(function()
		return provider:GetClipEvaluatorAsync(id)
	end)
	if not ok then
		log(label, false, tostring(result))
		return
	end
	local textOk, text = pcall(tostring, result)
	log(label, true, type(result), typeof(result), textOk, tostring(text))
end

probe("registered", registered)
probe("active", active)

sequence:Destroy()
