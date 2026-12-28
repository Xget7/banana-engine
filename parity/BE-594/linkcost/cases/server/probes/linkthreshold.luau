local Service = game:GetService("PathfindingService")
local V = Vector3.new
local O = V(2000, 400, 2600)
local function box(at, size, collide)
	local p = Instance.new("Part")
	p.Anchored = true
	p.CanCollide = collide ~= false
	p.Size = size
	p.CFrame = CFrame.new(O + at)
	p.Parent = workspace
	return p
end
box(V(0, -1, 0), V(120, 2, 120))
local wall = box(V(0, 9, -20), V(4, 20, 80))
local base = box(V(-10, 0, -20), V(1, 1, 1), false)
local function pin(x)
	local a = Instance.new("Attachment")
	a.Parent = base
	a.WorldPosition = O + V(x, 0, -20)
	return a
end
local near, far = pin(-8), pin(8)
local link = Instance.new("PathfindingLink")
link.Label = "Door"
link.Attachment0, link.Attachment1 = near, far
link.Parent = workspace
local function route(cost)
	local path = Service:CreatePath({ AgentCanJump = false, WaypointSpacing = math.huge, Costs = { Door = cost } })
	path:ComputeAsync(O + V(-20, 0, -20), O + V(20, 0, -20))
	local used, points = false, {}
	for _, w in path:GetWaypoints() do
		if w.Action == Enum.PathWaypointAction.Custom then
			used = true
		end
		points[#points + 1] = w.Position - O
	end
	return used, points
end
local function walk(points)
	local length, out = 0, {}
	for i, p in points do
		if i > 1 then
			length += (p - points[i - 1]).Magnitude
		end
		out[i] = string.format("%.2f,%.2f", p.X, p.Z)
	end
	return length, table.concat(out, " ")
end
for _, edge in { 0, 20, 40 } do
	wall.Size = V(4, 20, edge + 60)
	wall.CFrame = CFrame.new(O + V(0, 9, (edge - 60) / 2))
	for _, half in { 4, 8, 16 } do
		near.WorldPosition = O + V(-half, 0, -20)
		far.WorldPosition = O + V(half, 0, -20)
		task.wait(1)
		local _, around = route(math.huge)
		local length, shape = walk(around)
		local low, high = 0.5, 20
		local first, last = route(low), route(high)
		for _ = 1, 10 do
			local middle = (low + high) / 2
			if route(middle) then
				low = middle
			else
				high = middle
			end
		end
		log("BE-002", "threshold", "edge", edge, "length", half * 2, "at", string.format("%.2f", low), "cheapest", tostring(first), "dearest", tostring(last), "walk", string.format("%.2f", length), shape)
	end
end
log("done")
