local Service = game:GetService("PathfindingService")
local V = Vector3.new
local O = V(5200, 600, 5200)
local function box(at, size, material)
	local p = Instance.new("Part")
	p.Anchored = true
	p.Size = size
	p.CFrame = CFrame.new(O + at)
	if material then
		p.Material = material
	end
	p.Parent = workspace
	return p
end
local lanes = {}
local z = 0
for _, height in { 0.1, 1, 1.5, 2, 2.5, 3, 4, 8, 12 } do
	z += 90
	box(V(0, -0.5, z), V(90, 1, 60))
	box(V(-20, height / 2, z), V(16, height, 24), Enum.Material.Wood)
	lanes[#lanes + 1] = { height = height, z = z }
end
task.wait(2)
local function vec(p)
	return string.format("%.2f,%.2f,%.2f", p.X + 0, p.Y + 0, p.Z + 0)
end
for _, lane in lanes do
	for _, jump in { false, true } do
		for _, spot in { { "centre", -20 }, { "edge", -13 } } do
			for _, mode in { "start", "finish" } do
				local on = V(spot[2], lane.height, lane.z)
				local off = V(20, 0, lane.z)
				local a, b = on, off
				if mode == "finish" then
					a, b = off, on
				end
				local path = Service:CreatePath({ AgentCanJump = jump, WaypointSpacing = math.huge, Costs = { Wood = math.huge } })
				path:ComputeAsync(O + a, O + b)
				local points = path:GetWaypoints()
				local shown = {}
				for i, point in points do
					if i <= 2 or i > #points - 2 then
						shown[#shown + 1] = vec(point.Position - O - V(0, 0, lane.z)) .. " " .. point.Action.Name
					end
				end
				log("BE-002", "raisedpatch", lane.height, jump, spot[1], mode, path.Status.Name, #points, table.concat(shown, "|"))
			end
		end
	end
end
log("done")
