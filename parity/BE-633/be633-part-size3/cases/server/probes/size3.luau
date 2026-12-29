--! player
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
local made = {}
local function make(class, props)
	local v = Instance.new(class)
	for k, value in props do
		v[k] = value
	end
	v.Parent = workspace
	table.insert(made, v)
	return v
end
make("Part", { Name = "OwnFloor", Anchored = true, Size = Vector3.new(1200, 2, 200), Position = Vector3.new(400, 49, 0) })
make("SpawnLocation", { Anchored = true, Size = Vector3.new(6, 1, 6), Position = Vector3.new(500, 50.5, 60), Duration = 0 })
local character = player.Character or player.CharacterAdded:Wait()
local root = character:WaitForChild("HumanoidRootPart")
task.wait(2)
log("BE-029 age", "start", tostring(math.round(time())))
local function stand(x, z)
	character:PivotTo(CFrame.new(x, 53.5, z or 0))
end
local function owner(part)
	local ok, v = pcall(part.GetNetworkOwner, part)
	if not ok then
		return "error"
	end
	local auto = select(2, pcall(part.GetNetworkOwnershipAuto, part))
	return (v and "player" or "server") .. (auto == true and "" or " manual")
end
local function num(x)
	return tostring(math.round(x))
end
local function box(x, z, size, y)
	return make("Part", { Size = size or Vector3.new(2, 2, 2), Position = Vector3.new(x, y or (50 + (size and size.Y or 2) / 2), z or 0) })
end
local function done()
	for _, v in made do
		v:Destroy()
	end
	log("done")
end
local function awake(part)
	local a = Instance.new("Attachment")
	a.Parent = part
	local spin = Instance.new("AngularVelocity")
	spin.Attachment0, spin.MaxTorque, spin.AngularVelocity = a, 1e9, Vector3.new(0, 1, 0)
	spin.Parent = part
	return part
end
local function trial(label, build, x)
	stand(600)
	task.wait(1)
	local part = build()
	task.wait(2)
	local far = owner(part)
	stand(x)
	task.wait(1.5)
	local near = owner(part)
	local gap = num((root.Position - part.Position).Magnitude)
	stand(200)
	task.wait(1.5)
	local mid = owner(part)
	stand(600)
	task.wait(1.5)
	log("BE-029 own-trial", label, "at", x, "gap", gap, "far", far, "near", near, "then200", mid, "then600", owner(part))
	local model = part:FindFirstAncestorOfClass("Model")
	if model then
		model:Destroy()
	else
		part:Destroy()
	end
end
local function cube(size, spin)
	return function()
		local p = box(0, 0, Vector3.new(size, size, size))
		return spin and awake(p) or p
	end
end
for _, size in { 24 } do
	for _, x in { 24, 48, 56, 72, 100 } do
		trial("awake " .. size, cube(size, true), x)
	end
end
done()
