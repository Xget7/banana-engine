local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local made = {}
local template = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
local animate = template:FindFirstChild("Animate")
if animate then
	animate:Destroy()
end
local cases = {}
local function add(slot, angle, wall)
	local label, weight, own = "a " .. angle .. " wall " .. wall, 100, nil
	local base = Vector3.new(2000 + (slot % 8) * 50, 60, 800 + math.floor(slot / 8) * 90)
	local function block(at, size, props)
		local part = Instance.new("Part")
		part.Anchored, part.Size, part.Position = true, size, base + at
		if props then
			part.CustomPhysicalProperties = props
		end
		part.Parent = workspace
		made[#made + 1] = part
		return part
	end
	block(Vector3.new(-12, -0.5, -25), Vector3.new(30, 1, 70))
	local face = if wall then block(Vector3.new(2, 4, -25), Vector3.new(4, 8, 70), PhysicalProperties.new(0.7, wall, 0.5, weight, 1)) else nil
	local model = template:Clone()
	model:PivotTo(CFrame.new(base + Vector3.new(-2, 3.2, 0)))
	model.Parent = workspace
	made[#made + 1] = model
	local humanoid, root = model.Humanoid, model.HumanoidRootPart
	root:SetNetworkOwner(nil)
	if own then
		for _, part in model:GetDescendants() do
			if part:IsA("BasePart") then
				part.CustomPhysicalProperties = PhysicalProperties.new(0.7, own, 0.5, 1, 1)
			end
		end
	end
	local a = math.rad(angle)
	table.insert(cases, { label = label, base = base, model = model, humanoid = humanoid, root = root, wall = face, dir = Vector3.new(math.cos(a), 0, -math.sin(a)), touch = {} })
end
add(5, 15, 0.6)
task.wait(2)
for _, c in cases do
	c.humanoid:Move(c.dir, false)
end
local frames = 120
for f = 1, frames do
	RunService.Heartbeat:Wait()
	local t = workspace.DistributedGameTime
	for _, c in cases do
		local at = c.root.Position - c.base
		if f == 60 then
			c.from, c.when = at, t
		elseif f == frames then
			c.to, c.till = at, t
		end
		if f >= 60 and f % 5 == 0 and c.wall then
			for _, part in c.model:GetDescendants() do
				if part:IsA("BasePart") and part.CanCollide then
					if table.find(part:GetTouchingParts(), c.wall) then
						c.touch[part.Name] = (c.touch[part.Name] or 0) + 1
					end
				end
			end
		end
	end
end
for _, c in cases do
	local dt = c.till - c.when
	local names = {}
	for name, count in c.touch do
		table.insert(names, name .. ":" .. count)
	end
	table.sort(names)
	local root = c.root
	local at, up, look = root.Position - c.base, root.CFrame.UpVector, root.CFrame.LookVector
	local yaw = math.floor(math.deg(math.atan2(-look.Z, look.X)) + 0.5)
	log("BE-646", c.label, string.format("rest x %.2f yaw %d lean %.2f", at.X, yaw, math.abs(up.X)))
end
for _, item in made do
	item:Destroy()
end
template:Destroy()
log("done")
