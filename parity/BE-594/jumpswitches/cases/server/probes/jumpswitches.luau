local Service = game:GetService("PathfindingService")
local V = Vector3.new
local O = V(3600, 300, -3600)
local function box(at, size)
	local p = Instance.new("Part")
	p.Anchored = true
	p.Size = size
	p.CFrame = CFrame.new(O + at)
	p.Parent = workspace
end
local cases = {}
local z = 0
local function case(name, gap, out, from, to)
	z += 90
	box(V(-18 - gap / 2, -1, z), V(36, 2, 60))
	box(V(18 + gap / 2, -1, z), V(36, 2, 60))
	box(V(0, -1, z + out), V(gap, 2, 8))
	cases[#cases + 1] = { name = name, gap = gap, out = out, z = z, from = from or 0.5, to = to or 0.5 }
end
for out = 8, 26, 2 do
	case("out", 4, out)
end
for _, gap in { 2, 3, 5, 6, 7 } do
	case("gap", gap, 16)
end
for _, from in { -16, -8, 8 } do
	case("start", 4, 16, from, 0.5)
end
for _, both in { -16, -8, 8 } do
	case("both", 4, 16, both, both)
end
task.wait(2)
local function walk(c, cost)
	local path = Service:CreatePath({ AgentCanJump = true, WaypointSpacing = math.huge, Costs = { Jump = cost } })
	path:ComputeAsync(O + V(-30, 0, c.z + c.from), O + V(30, 0, c.z + c.to))
	local length, last, points, jumped = 0, nil, {}, false
	for _, w in path:GetWaypoints() do
		if last then
			length += (w.Position - last).Magnitude
		end
		last = w.Position
		points[#points + 1] = string.format("%.1f,%.1f%s", w.Position.X - O.X, w.Position.Z - O.Z - c.z, w.Action == Enum.PathWaypointAction.Jump and "J" or "")
		jumped = jumped or w.Action == Enum.PathWaypointAction.Jump
	end
	return jumped, length, table.concat(points, " ")
end
for _, c in cases do
	local lo, hi = 0.5, 40
	if not walk(c, lo) then
		log("BE-594", "switch", c.name, c.gap, c.out, c.from, c.to, "never")
		continue
	end
	for _ = 1, 11 do
		local mid = (lo + hi) / 2
		if walk(c, mid) then
			lo = mid
		else
			hi = mid
		end
	end
	local _, _, near = walk(c, lo)
	local _, around = walk(c, hi)
	log("BE-594", "switch", c.name, c.gap, c.out, c.from, c.to, string.format("%.2f", lo), string.format("%.2f", around), near)
end
log("done")
