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
local distances = { 24, 48, 66, 90, 130 }
local function sweep(label, part, extra)
	for _, x in distances do
		stand(600)
		task.wait(0.6)
		stand(x)
		task.wait(0.8)
		log("BE-029 own-factor", label, x, "owner", owner(part), extra and extra() or "")
	end
end
local heavy = box(0, 0)
heavy.CustomPhysicalProperties = PhysicalProperties.new(100, 0.3, 0.5)
sweep("dense", heavy)
heavy:Destroy()
local chain = {}
for i = 1, 12 do
	chain[i] = box(-(i - 1) * 8, 20, Vector3.new(8, 2, 2))
end
for _, x in { 24, 66, 130 } do
	stand(600, 20)
	task.wait(0.6)
	stand(x, 20)
	task.wait(1.2)
	local out = {}
	for _, i in { 1, 4, 8, 12 } do
		table.insert(out, i .. "=" .. owner(chain[i]))
	end
	log("BE-029 own-factor", "touching chain", x, table.concat(out, " "))
end
for _, v in chain do
	v:Destroy()
end
for _, rig in { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 } do
	local npc = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), rig)
	npc:PivotTo(CFrame.new(0, 54, 0))
	npc.Parent = workspace
	table.insert(made, npc)
	task.wait(1)
	sweep("npc " .. rig.Name, npc.HumanoidRootPart)
	npc:Destroy()
end
local ball = box(150, -30, Vector3.new(4, 4, 4))
ball.Shape = Enum.PartType.Ball
stand(0, -20)
task.wait(1.5)
ball.AssemblyLinearVelocity = Vector3.new(-40, 0, 0)
local last
for i = 1, 40 do
	local now = owner(ball)
	if now ~= last then
		log("BE-029 own-moving", "toward", "owner", now, "x", num(ball.Position.X / 10) .. "0", "speed", num(ball.AssemblyLinearVelocity.Magnitude / 5) .. "x5")
		last = now
	end
	task.wait(0.2)
end
ball:Destroy()
local flyer = box(10, -30)
stand(0, -20)
task.wait(1.5)
log("BE-029 own-moving", "before throw", owner(flyer))
flyer.AssemblyLinearVelocity = Vector3.new(120, 60, 0)
for i = 1, 8 do
	task.wait(0.25)
	log("BE-029 own-moving", "thrown", i, owner(flyer), "vx", num(flyer.AssemblyLinearVelocity.X / 20) .. "x20")
end
done()
