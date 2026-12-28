local Service = game:GetService("PathfindingService")
local V = Vector3.new
local O = V(2000, 400, 2000)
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
local wall = box(V(0, 9, -15), V(4, 20, 70))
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
local function uses(cost)
	local path = Service:CreatePath({ AgentCanJump = false, WaypointSpacing = math.huge, Costs = { Door = cost } })
	path:ComputeAsync(O + V(-20, 0, -20), O + V(20, 0, -20))
	local length, used, last = 0, false, nil
	for _, w in path:GetWaypoints() do
		if w.Action == Enum.PathWaypointAction.Custom then
			used = true
		end
		if last then
			length += (w.Position - last).Magnitude
		end
		last = w.Position
	end
	return used, length, path.Status.Name
end
local function sweep(name, costs)
	local lo, hi = 0, nil
	for _, cost in costs do
		local used = uses(cost)
		if used then
			lo = cost
		elseif not hi then
			hi = cost
		end
	end
	local _, length, status = uses(math.huge)
	log("BE-002", "link cost", name, "last used", lo, "first walked", tostring(hi), "walk", string.format("%.0f", length), status)
end
local costs = {}
for i = 1, 80 do
	costs[i] = i / 4
end
for _, half in { 4, 8, 16 } do
	near.WorldPosition = O + V(-half, 0, -20)
	far.WorldPosition = O + V(half, 0, -20)
	task.wait(1)
	sweep("length " .. half * 2, costs)
end
wall.Parent = nil
for _, half in { 4, 8, 16 } do
	near.WorldPosition = O + V(-half, 0, -20)
	far.WorldPosition = O + V(half, 0, -20)
	task.wait(1)
	for _, cost in { 0.1, 0.25, 0.5, 0.75, 0.9, 1 } do
		local used = uses(cost)
		log("BE-002", "link cost straight", half * 2, cost, tostring(used))
	end
end
log("done")
