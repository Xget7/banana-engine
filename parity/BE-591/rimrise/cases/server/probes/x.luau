local Service = game:GetService("PathfindingService")
local T = workspace.Terrain
local V = Vector3.new
local function num(x)
	return string.format("%.2f", x)
end
local lanes = {}
for i, rise in { 1, 2, 3 } do
	local o = V(3104, 200, 3104 + (i - 1) * 128)
	lanes[i] = { o = o, rise = rise }
	T:FillBlock(CFrame.new(o + V(0, (rise - 8) / 2, 0)), V(40, 8 + rise, 24), Enum.Material.Grass)
end
task.wait(5)
for _, lane in lanes do
	for _, z in { -11, -8, -4, 0, 4, 8, 11 } do
		local path = Service:CreatePath({ AgentCanJump = false, WaypointSpacing = 2 })
		path:ComputeAsync(lane.o + V(-19, lane.rise + 3, z), lane.o + V(19, lane.rise + 3, z))
		local shown = {}
		for j, w in path:GetWaypoints() do
			local p = w.Position - lane.o
			shown[j] = num(p.X) .. "," .. num(p.Y) .. "," .. num(p.Z)
		end
		log("BE-591", "rise" .. lane.rise, z, path.Status.Name, table.concat(shown, "|"))
	end
end
for _, lane in lanes do
	T:FillBlock(CFrame.new(lane.o), V(64, 48, 48), Enum.Material.Air)
end
log("done")
