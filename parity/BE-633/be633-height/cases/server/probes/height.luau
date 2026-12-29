--! player
local Players = game:GetService("Players")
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
for i, height in { 10, 25, 50, 75, 100, 150, 200, 300, 600, 2000 } do
	local angle = i / 10 * 2 * math.pi
	local base = at + Vector3.new(math.cos(angle) * 12, height, math.sin(angle) * 12)
	part(Vector3.new(4, 1, 4), base - Vector3.yAxis * 1.5, true)
	parts[i] = { height = height, part = part(Vector3.new(2, 2, 2), base, false), seen = {} }
end
for _, wait in { 0.5, 2.5, 9, 12 } do
	task.wait(wait)
	for _, p in parts do
		p.seen[#p.seen + 1] = p.part:GetNetworkOwner() and "player" or "server"
	end
end
for _, p in parts do
	log("BE-633 height", p.height, table.concat(p.seen, " "))
end
for _, p in made do
	p:Destroy()
end
log("done")
