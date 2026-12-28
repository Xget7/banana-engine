--! client
local Service = game:GetService("PathfindingService")
local V = Vector3.new
local O = V(800, 500, game:GetService("RunService"):IsServer() and 800 or 1200)
local made = {}
local function make(class, parent, props)
	local object = Instance.new(class)
	for k, v in props do
		object[k] = v
	end
	object.Parent = parent
	made[#made + 1] = object
	return object
end
local function box(x, y, z, sx, sy, sz)
	return make("Part", workspace, { Anchored = true, Size = V(sx, sy, sz), CFrame = CFrame.new(O + V(x, y, z)) })
end
local function pin(part, at)
	local a = make("Attachment", part, {})
	a.WorldPosition = O + at
	return a
end
local function route(label, from, to, spacing)
	local path = Service:CreatePath({ AgentRadius = 2, AgentCanJump = false, WaypointSpacing = spacing or 8 })
	path:ComputeAsync(O + from, O + to)
	local out = {}
	for _, w in path:GetWaypoints() do
		local p = w.Position - O
		out[#out + 1] = string.format("%.2f,%.2f,%.2f:%s:%s", p.X, p.Y, p.Z, w.Action.Name, w.Label)
	end
	log("BE-002", label, path.Status.Name, #out, table.concat(out, " "))
	return path
end
local function clear()
	for _, object in made do
		object:Destroy()
	end
	table.clear(made)
	task.wait(0.5)
end
local ok, why = pcall(function()
	local left = box(-40, -1, 0, 30, 2, 24)
	local right = box(40, -1, 0, 30, 2, 60)
	make("PathfindingLink", workspace, { Attachment0 = pin(left, V(-30, 0, 0.5)), Attachment1 = pin(right, V(30, 0, 0.5)), Label = "Boat" })
	box(40, 5, 8, 12, 10, 4)
	task.wait(1)
	route("turn from the end", V(-30, 0, 0.5), V(40, 0, 24))
	route("turn from near the end", V(-32, 0, 0.5), V(40, 0, 24))
	route("turn from the start", V(-50, 0, 0.5), V(40, 0, 24))
	route("turn to the end", V(40, 0, 24), V(-30, 0, 0.5))
	clear()
	local floor = box(0, -1, 0, 100, 2, 40)
	local wall = box(0, 9, -5, 2, 20, 30)
	make("PathfindingLink", workspace, { Attachment0 = pin(floor, V(-8, 0, -10)), Attachment1 = pin(floor, V(8, 0, -10)), Label = "Door" })
	task.wait(1)
	local path = route("over floor", V(-20, 0, -10), V(20, 0, -10))
	wall:Destroy()
	task.wait(1)
	log("BE-002", "over floor open occlusion", path:CheckOcclusionAsync(1))
	for i = 4, 6 do
		local ok, result = pcall(path.CheckOcclusionAsync, path, i)
		log("BE-002", "over floor open occlusion from", i, ok, tostring(result))
	end
end)
if not ok then
	log("ABORT", why)
end
clear()
log("done")
