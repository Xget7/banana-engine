--! player
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
local character = player.Character or player.CharacterAdded:Wait()
local root = character:WaitForChild("HumanoidRootPart")
task.wait(1)
local made, parts = {}, {}
local function part(size, at, anchored)
	local p = Instance.new("Part")
	p.Anchored, p.Size, p.Position, p.Parent = anchored, size, at, workspace
	made[#made + 1] = p
	return p
end
local at = root.Position
for _, gap in {
	Vector3.new(40, 0, 0), Vector3.new(40, 0, 40), Vector3.new(0, 40, 0), Vector3.new(40, 40, 0), Vector3.new(-40, 40, 40),
	Vector3.new(0, 60, 0), Vector3.new(-40, 60, 0), Vector3.new(-40, 20, 0), Vector3.new(-60, 20, 0), Vector3.new(0, -40, 0),
	Vector3.new(50, 0, 0), Vector3.new(0, 0, 60), Vector3.new(0, 50, 0),
} do
	part(Vector3.new(4, 1, 4), at + gap - Vector3.yAxis * 1.5, true)
	parts[#parts + 1] = { gap = gap, part = part(Vector3.new(2, 2, 2), at + gap, false) }
end
local start = os.clock()
while os.clock() - start < 27 do
	RunService.Heartbeat:Wait()
	for _, p in parts do
		if not p.taken and p.part:GetNetworkOwner() then
			p.taken = os.clock() - start
		end
	end
end
local first = parts[1].taken or 0
for _, p in parts do
	log("BE-633 reach", p.gap.X, p.gap.Y, p.gap.Z, p.taken and string.format("%.0f s after the first", p.taken - first) or "never")
end
for _, p in made do
	p:Destroy()
end
log("done")
