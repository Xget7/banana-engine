local Service = game:GetService("PathfindingService")
local V = Vector3.new
local O = V(3600, 300, -3600)
local function box(at, size, props)
	local p = Instance.new("Part")
	p.Anchored = true
	p.Size = size
	p.CFrame = CFrame.new(O + at)
	for key, value in props or {} do
		p[key] = value
	end
	p.Parent = workspace
	return p
end
local patches = {}
local z = 0
for _, length in { 16, 32 } do
	for _, width in { 2, 4, 6, 8, 10, 12 } do
		z += 90
		box(V(0, -0.5, z), V(80, 1, 80))
		box(V(0, 0.05, z), V(width, 0.1, length), { Material = Enum.Material.Grass })
		patches[#patches + 1] = { width = width, length = length, z = z }
	end
end
local jumps = {}
for _, out in { 12, 20 } do
	z += 90
	box(V(-20, -1, z), V(36, 2, 60))
	box(V(20, -1, z), V(36, 2, 60))
	box(V(0, -1, z + out), V(4, 2, 8))
	jumps[#jumps + 1] = { out = out, z = z }
end
task.wait(2)
local function bisect(over)
	local low, high = 1, 64
	if not over(low) then
		return "below 1"
	end
	if over(high) then
		return "above 64"
	end
	for _ = 1, 10 do
		local middle = (low + high) / 2
		if over(middle) then
			low = middle
		else
			high = middle
		end
	end
	return string.format("%.2f", low)
end
local function walk(at, costs, a, b, jump)
	local path = Service:CreatePath({ AgentCanJump = jump, WaypointSpacing = math.huge, Costs = costs })
	path:ComputeAsync(O + at + a, O + at + b)
	local length, last, points, jumped = 0, nil, {}, false
	for _, w in path:GetWaypoints() do
		if last then
			length += (w.Position - last).Magnitude
		end
		last = w.Position
		points[#points + 1] = w.Position - O - at
		jumped = jumped or w.Action == Enum.PathWaypointAction.Jump
	end
	return points, length, jumped
end
for _, patch in patches do
	local at = V(0, 0, patch.z)
	local a, b = V(-20, 0, 0), V(20, 0, 0)
	local function over(cost)
		local points = walk(at, { Grass = cost }, a, b, false)
		for _, p in points do
			if math.abs(p.Z) > patch.length / 2 - 1 then
				return false
			end
		end
		return true
	end
	local _, around = walk(at, { Grass = math.huge }, a, b, false)
	log("BE-002", "patchswitch", patch.width, patch.length, "walks over up to", bisect(over), "around", string.format("%.2f", around))
end
for _, case in jumps do
	local at = V(0, 0, case.z)
	local a, b = V(-30, 0, 0.5), V(30, 0, 0.5)
	local function over(cost)
		local _, _, jumped = walk(at, { Jump = cost }, a, b, true)
		return jumped
	end
	local _, around = walk(at, { Jump = math.huge }, a, b, true)
	log("BE-002", "jumpswitch", case.out, "jumps up to", bisect(over), "around", string.format("%.2f", around))
end
log("done")
