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
local function case(name, gap, out, dx, wl, wr)
	z += 90
	box(V(dx - wl / 2 - gap / 2, -1, z), V(wl, 2, 60))
	box(V(dx + wr / 2 + gap / 2, -1, z), V(wr, 2, 60))
	box(V(dx, -1, z + out), V(gap, 2, 8))
	cases[#cases + 1] = { name = name, gap = gap, out = out, z = z, from = 0.5, to = 0.5, dx = dx, wl = wl, wr = wr }
end
for _, dx in { 16, 32 } do
	for _, out in { 8, 10, 14, 18, 22 } do
		case("x" .. dx, 4, out, dx, 36, 36)
	end
end
for _, out in { 8, 10, 14, 18, 22 } do
	case("thin", 4, out, 0, 24, 48)
end
for _, out in { 8, 10, 14, 18, 22 } do
	case("wide", 4, out, 0, 14, 36)
end
task.wait(2)
local function walk(c, cost)
	local path = Service:CreatePath({ AgentCanJump = true, WaypointSpacing = math.huge, Costs = { Jump = cost } })
	path:ComputeAsync(O + V(c.dx - math.min(30, c.wl - 4), 0, c.z + c.from), O + V(c.dx + math.min(30, c.wr - 4), 0, c.z + c.to))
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
