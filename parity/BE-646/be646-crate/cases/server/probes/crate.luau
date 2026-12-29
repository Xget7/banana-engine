local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local made, cases = {}, {}
local template = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
local animate = template:FindFirstChild("Animate")
if animate then
	animate:Destroy()
end
local function lean(part)
	return math.deg(math.acos(math.clamp(part.CFrame.UpVector.Y, -1, 1)))
end
local function add(label, body, offset, size)
	local base = Vector3.new(3000 + #cases * 40, 60, 1200)
	local floor = Instance.new("Part")
	floor.Anchored, floor.Size, floor.Position, floor.Parent = true, Vector3.new(30, 1, 30), base - Vector3.yAxis * 0.5, workspace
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
	model:PivotTo(CFrame.new(base + Vector3.new(0, 3.05, 0)))
	model.Parent = workspace
	made[#made + 1] = model
	model.HumanoidRootPart:SetNetworkOwner(nil)
	cases[#cases + 1] = { label = label, model = model, root = model.HumanoidRootPart, offset = offset, size = size, most = 0, root_most = 0 }
end
local flat = Vector3.new(3, 1, 3)
add("root centered", "root", 0, flat)
add("root offset 0.3", "root", 0.3, flat)
add("root offset 0.8", "root", 0.8, flat)
add("rig centered", "rig", 0, flat)
add("rig offset 0.2", "rig", 0.2, flat)
for _ = 1, 60 do
	RunService.Heartbeat:Wait()
end
for _, c in cases do
	local top = c.model:FindFirstChild("Head") or c.root
	local load = Instance.new("Part")
	load.Size = c.size
	load.CustomPhysicalProperties = PhysicalProperties.new(0.7, 0.3, 0.5, 1, 1)
	load.Position = Vector3.new(c.root.Position.X + c.offset, top.Position.Y + top.Size.Y / 2 + c.size.Y / 2 + 0.01, top.Position.Z)
	load.Parent = workspace
	load:SetNetworkOwner(nil)
	c.load, c.start = load, load.Position
	made[#made + 1] = load
end
for _ = 1, 180 do
	RunService.Heartbeat:Wait()
	for _, c in cases do
		c.most = math.max(c.most, lean(c.load))
		c.root_most = math.max(c.root_most, lean(c.root))
	end
end
for _, c in cases do
	local moved = c.load.Position - c.start
	log("BE-646", c.label .. " load most lean", string.format("%.0f", c.most))
	log("BE-646", c.label .. " load lean", string.format("%.0f", lean(c.load)))
	log("BE-646", c.label .. " root most lean", string.format("%.0f", c.root_most))
	log("BE-646", c.label .. " load moved", string.format("%.1f %.1f", moved.X, moved.Y))
end
for _, item in made do
	item:Destroy()
end
template:Destroy()
log("done")
