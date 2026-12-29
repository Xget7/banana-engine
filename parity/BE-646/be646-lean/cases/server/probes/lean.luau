local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local made = {}
local template = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
local animate = template:FindFirstChild("Animate")
if animate then
	animate:Destroy()
end
local cases = {}
local function add(label, body, axis, torque, drop)
	local slot = #cases
	local base = Vector3.new(3000 + (slot % 4) * 40, 60, 800 + math.floor(slot / 4) * 40)
	local floor = Instance.new("Part")
	floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(30, 1, 30), base + Vector3.new(0, -0.5, 0), workspace
	made[#made + 1] = floor
	local model
	if body == "root" then
		model = Instance.new("Model")
		local only = Instance.new("Part")
		only.Name, only.Size, only.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), model
		local h = Instance.new("Humanoid")
		h.RequiresNeck, h.HipHeight, h.Parent = false, 2, model
		model.PrimaryPart = only
	else
		model = template:Clone()
	end
	for _, part in model:GetDescendants() do
		if part:IsA("BasePart") then
			part.CustomPhysicalProperties = PhysicalProperties.new(0.7, 0.3, 0.5, 1, 1)
		end
	end
	model:PivotTo(CFrame.new(base + Vector3.new(0, 3.2 + drop, 0)))
	model.Parent = workspace
	made[#made + 1] = model
	local root = model.HumanoidRootPart
	root:SetNetworkOwner(nil)
	table.insert(cases, { label = label, model = model, root = root, axis = axis, torque = torque, most = 0 })
end
for _, body in { "root", "rig" } do
	add(body .. " torque x 1500", body, Vector3.xAxis, 1500, 0)
	add(body .. " torque z 1500", body, Vector3.zAxis, 1500, 0)
end
add("rig drop 10", "rig", Vector3.xAxis, 0, 10)
add("rig drop 40", "rig", Vector3.xAxis, 0, 40)
local function lean(c)
	return math.deg(math.acos(math.clamp(c.root.CFrame.UpVector.Y, -1, 1)))
end
for _, c in cases do
	if c.torque == 0 then
		continue
	end
	local attachment = Instance.new("Attachment")
	attachment.Parent = c.root
	local mover = Instance.new("Torque")
	mover.Torque = c.axis * c.torque
	mover.RelativeTo, mover.Attachment0 = Enum.ActuatorRelativeTo.World, attachment
	mover.Parent = c.root
end
for _ = 1, 90 do
	RunService.Heartbeat:Wait()
	for _, c in cases do
		c.most = math.max(c.most, lean(c))
	end
end
for _, c in cases do
	if c.torque == 0 then
		log("BE-646", c.label, string.format("most lean %.0f", c.most))
	else
		log("BE-646", c.label, string.format("held lean %.1f", lean(c)))
	end
end
for _, item in made do
	item:Destroy()
end
template:Destroy()
log("done")
