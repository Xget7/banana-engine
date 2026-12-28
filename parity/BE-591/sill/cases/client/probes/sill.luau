--! client
local Service = game:GetService("PathfindingService")
local V = Vector3.new
local O = V(-6000, 800, game:GetService("RunService"):IsServer() and -2000 or -5000)
local made = {}
local function box(at, size, collide)
	local p = Instance.new("Part")
	p.Anchored = true
	p.CanCollide = collide ~= false
	p.Size = size
	p.CFrame = CFrame.new(O + at)
	p.Parent = workspace
	made[#made + 1] = p
	return p
end
local lanes = {}
local z = 0
for _, kind in { "short", "wide", "plain" } do
	for _, gap in { 0.5, 1, 1.5, 2, 2.5, 3, 4 } do
		z += 80
		box(V(0, -1, z), V(80, 2, 24))
		if kind == "plain" then
			box(V(0, gap / 2, z), V(2, gap, 24))
		else
			box(V(0, 9, z), V(2, 20, 24))
			local zone = box(V(0, (gap + 19) / 2, z), V(2, 19 - gap, kind == "short" and 20 or 26), false)
			local m = Instance.new("PathfindingModifier")
			m.PassThrough = true
			m.Parent = zone
		end
		lanes[#lanes + 1] = { kind = kind, gap = gap, z = z }
	end
end
task.wait(2)
for _, lane in lanes do
	local out = {}
	for _, radius in { 1, 2, 4 } do
		local path = Service:CreatePath({ AgentRadius = radius, AgentCanJump = false, WaypointSpacing = 8 })
		path:ComputeAsync(O + V(-25, 0, lane.z + 0.5), O + V(25, 0, lane.z + 0.5))
		local top, through = 0, ""
		for _, w in path:GetWaypoints() do
			local p = w.Position - O
			top = math.max(top, p.Y)
			if math.abs(p.X) < 2 then
				through = string.format(" y %.1f", p.Y)
			end
		end
		out[#out + 1] = radius .. ":" .. path.Status.Name .. through
	end
	log("BE-002", "sill", lane.kind, lane.gap, table.concat(out, " | "))
end
for _, p in made do
	p:Destroy()
end
log("done")
