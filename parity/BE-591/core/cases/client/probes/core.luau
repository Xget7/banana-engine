--! client
local RunService = game:GetService("RunService")
local SERVER = RunService:IsServer()
local Service = game:GetService("PathfindingService")
local V = Vector3.new
local base = V(-4400, 900, SERVER and -4000 or -3400)
local owned = {}
local function num(x)
	local s = string.format("%.2f", x)
	return s == "-0.00" and "0.00" or s
end
local function vec(p)
	p -= base
	return num(p.X) .. "," .. num(p.Y) .. "," .. num(p.Z)
end
local function box(at, size, props)
	local p = Instance.new("Part")
	owned[#owned + 1] = p
	p.Anchored = true
	p.Size = size
	p.CFrame = CFrame.new(base + at)
	for k, v in props or {} do
		p[k] = v
	end
	p.Parent = workspace
	return p
end
local function clear()
	for _, p in owned do
		p:Destroy()
	end
	table.clear(owned)
	task.wait(0.4)
end
local function list(path)
	local out = {}
	for _, w in path:GetWaypoints() do
		out[#out + 1] = vec(w.Position) .. " " .. w.Action.Name .. " " .. w.Label
	end
	return path.Status.Name .. " " .. #out .. " " .. table.concat(out, "|")
end
local function try(label, fn)
	local r = table.pack(pcall(fn))
	local out = {}
	for i = 2, r.n do
		out[#out + 1] = tostring(r[i])
	end
	log("BE-002", label, r[1] and "ok" or "err", table.concat(out, " "))
end
local function compute(label, opts, a, b)
	try(label, function()
		local path = Service:CreatePath(opts)
		path:ComputeAsync(base + a, base + b)
		return list(path)
	end)
end
local function floor()
	box(V(0, -0.5, 0), V(60, 1, 40))
end
local a, b = V(-20, 0, 0), V(20, 0, 0)
local function section(name, fn)
	local ok, why = pcall(fn)
	if not ok then
		log("BE-002", name, "ABORT", why)
	end
	clear()
end

section("open", function()
	floor()
	task.wait(0.4)
	compute("open default", nil, a, b)
	compute("open spacing 4", { WaypointSpacing = 4 }, a, b)
	compute("open spacing huge", { WaypointSpacing = math.huge }, a, b)
	compute("open same point", nil, a, a)
	compute("open above start", nil, a + V(0, 3, 0), b)
	compute("open high start", nil, a + V(0, 30, 0), b)
	compute("open off floor finish", nil, a, V(80, 0, 0))
	compute("open no floor start", nil, V(-80, 0, 0), b)
	compute("open spacing zero", { WaypointSpacing = 0 }, a, b)
	compute("open spacing negative", { WaypointSpacing = -1 }, a, b)
	compute("open radius zero", { AgentRadius = 0, WaypointSpacing = math.huge }, a, b)
	compute("open radius string", { AgentRadius = "2", WaypointSpacing = math.huge }, a, b)
	compute("open radius bad", { AgentRadius = "x" }, a, b)
	compute("open unknown option", { Nope = 1, WaypointSpacing = math.huge }, a, b)
	try("create bad", function()
		return Service:CreatePath(5)
	end)
	try("create type", function()
		return typeof(Service:CreatePath()), Service:CreatePath().ClassName, Service:CreatePath().Status.Name
	end)
	try("compute no args", function()
		return Service:CreatePath():ComputeAsync()
	end)
	try("compute bad", function()
		return Service:CreatePath():ComputeAsync("a", b)
	end)
	try("status write", function()
		Service:CreatePath().Status = Enum.PathStatus.Success
	end)
	try("waypoints before", function()
		return #Service:CreatePath():GetWaypoints()
	end)
	try("yields", function()
		local path = Service:CreatePath()
		local resumed = false
		task.defer(function()
			resumed = true
		end)
		path:ComputeAsync(base + a, base + b)
		return resumed
	end)
	try("find async", function()
		return list(Service:FindPathAsync(base + a, base + b))
	end)
	try("raw async", function()
		return list(Service:ComputeRawPathAsync(base + a, base + b, 100))
	end)
	try("smooth async", function()
		return list(Service:ComputeSmoothPathAsync(base + a, base + b, 100))
	end)
	try("raw short", function()
		return list(Service:ComputeRawPathAsync(base + a, base + b, 10))
	end)
	try("raw too long", function()
		return list(Service:ComputeRawPathAsync(base + a, base + b, 600))
	end)
	try("point coordinates", function()
		local out = {}
		for _, p in Service:FindPathAsync(base + a, base + b):GetPointCoordinates() do
			out[#out + 1] = vec(p)
		end
		return #out, table.concat(out, "|")
	end)
	try("empty cutoff", function()
		return Service.EmptyCutoff
	end)
	try("occlusion clear", function()
		local path = Service:FindPathAsync(base + a, base + b)
		return path:CheckOcclusionAsync(1)
	end)
	try("occlusion zero", function()
		return Service:FindPathAsync(base + a, base + b):CheckOcclusionAsync(0)
	end)
	try("occlusion large", function()
		return Service:FindPathAsync(base + a, base + b):CheckOcclusionAsync(1000)
	end)
	try("occlusion string", function()
		return Service:FindPathAsync(base + a, base + b):CheckOcclusionAsync("x")
	end)
end)
section("detour", function()
	floor()
	box(V(0, 5, -4), V(2, 10, 24))
	task.wait(0.4)
	compute("detour", { WaypointSpacing = math.huge }, a, b)
	compute("detour radius 4", { AgentRadius = 4, WaypointSpacing = math.huge }, a, b)
	compute("detour spaced", { WaypointSpacing = 6 }, a, b)
end)
for _, gap in { 2, 3, 4, 5, 6 } do
	section("narrow " .. gap, function()
		floor()
		box(V(0, 5, -10 - gap / 4), V(2, 10, 20 - gap / 2))
		box(V(0, 5, 10 + gap / 4), V(2, 10, 20 - gap / 2))
		task.wait(0.4)
		for _, radius in { 1, 2 } do
			compute("narrow " .. gap .. " radius " .. radius, { AgentRadius = radius, WaypointSpacing = math.huge }, a, b)
		end
	end)
end
section("blocked", function()
	floor()
	box(V(-20, 3, 0), V(4, 6, 4))
	task.wait(0.4)
	compute("blocked start", { WaypointSpacing = math.huge }, a, b)
	compute("blocked finish", { WaypointSpacing = math.huge }, b, a)
end)
section("sealed", function()
	floor()
	box(V(0, 8, 0), V(2, 16, 40))
	task.wait(0.4)
	compute("sealed", nil, a, b)
	compute("sealed jump", { AgentCanJump = true }, a, b)
end)
for _, height in { 1, 2, 4, 6, 8, 10 } do
	section("barrier " .. height, function()
		floor()
		box(V(0, height / 2, 0), V(2, height, 40))
		task.wait(0.4)
		compute("barrier " .. height .. " jump", { WaypointSpacing = math.huge }, a, b)
		compute("barrier " .. height .. " walk", { WaypointSpacing = math.huge, AgentCanJump = false }, a, b)
	end)
end
section("costs", function()
	floor()
	box(V(0, 0.05, 0), V(8, 0.1, 16), { Material = Enum.Material.Grass, CanCollide = true })
	task.wait(0.4)
	for _, cost in { 1, 1.5, 4, 100, math.huge } do
		compute("cost grass " .. cost, { WaypointSpacing = math.huge, Costs = { Grass = cost } }, a, b)
	end
	compute("cost plastic huge", { WaypointSpacing = math.huge, Costs = { Plastic = math.huge } }, a, b)
	compute("cost bad type", { WaypointSpacing = math.huge, Costs = { Grass = "x" } }, a, b)
	compute("cost bad table", { WaypointSpacing = math.huge, Costs = 5 }, a, b)
end)
for _, height in { 3, 4, 5, 6 } do
	section("lintel " .. height, function()
		floor()
		box(V(0, 5, -11), V(2, 10, 18))
		box(V(0, 5, 11), V(2, 10, 18))
		box(V(0, height + 2, 0), V(2, 4, 4))
		task.wait(0.4)
		for _, agent in { 2, 5 } do
			compute("lintel " .. height .. " agent " .. agent, { AgentHeight = agent, AgentCanJump = false, WaypointSpacing = math.huge }, a, b)
		end
	end)
end
for _, angle in { 15, 45, 70 } do
	section("turned " .. angle, function()
		floor()
		local wall = box(V(0, 5, 0), V(2, 10, 20))
		wall.CFrame *= CFrame.Angles(0, math.rad(angle), 0)
		task.wait(0.4)
		compute("turned " .. angle, { WaypointSpacing = math.huge }, a, b)
		compute("turned " .. angle .. " back", { WaypointSpacing = math.huge }, b, a)
	end)
end
section("moving", function()
	floor()
	task.wait(0.4)
	local path = Service:CreatePath({ WaypointSpacing = 4 })
	local events = {}
	path.Blocked:Connect(function(i)
		events[#events + 1] = "B" .. i
	end)
	path.Unblocked:Connect(function(i)
		events[#events + 1] = "U" .. i
	end)
	path:ComputeAsync(base + a, base + b)
	log("BE-002", "moving first", list(path))
	local wall = box(V(40, 3, 30), V(2, 6, 10))
	task.wait(1)
	log("BE-002", "moving far wall", table.concat(events, ","), path:CheckOcclusionAsync(1))
	wall.CFrame = CFrame.new(base + V(2, 3, 0))
	task.wait(1.5)
	log("BE-002", "moving on path", table.concat(events, ","))
	log("BE-002", "moving occlusion", path:CheckOcclusionAsync(1), path:CheckOcclusionAsync(8), path.Status.Name, #path:GetWaypoints())
	table.clear(events)
	wall.CFrame = CFrame.new(base + V(40, 3, 30))
	task.wait(1.5)
	log("BE-002", "moving removed", table.concat(events, ","), path:CheckOcclusionAsync(1))
	table.clear(events)
	path:ComputeAsync(base + a, base + b)
	log("BE-002", "moving recompute", list(path), table.concat(events, ","))
	path:ComputeAsync(base + a, base + V(80, 0, 0))
	log("BE-002", "moving recompute fail", list(path))
	path:Destroy()
	try("destroyed waypoints", function()
		return #path:GetWaypoints(), path.Status.Name
	end)
	try("destroyed compute", function()
		path:ComputeAsync(base + a, base + b)
		return path.Status.Name
	end)
end)
try("waypoint new", function()
	local w = PathWaypoint.new(V(1, 2, 3), Enum.PathWaypointAction.Jump, "x")
	return tostring(w.Position), w.Action.Name, w.Label
end)
try("waypoint default", function()
	local w = PathWaypoint.new()
	return tostring(w.Position), w.Action.Name, w.Label
end)
try("waypoint bad", function()
	return PathWaypoint.new("x")
end)
try("waypoint string", function()
	return tostring(PathWaypoint.new(V(1, 2, 3)))
end)
try("waypoint equal", function()
	return PathWaypoint.new(V(1, 2, 3)) == PathWaypoint.new(V(1, 2, 3))
end)
try("waypoint write", function()
	PathWaypoint.new().Label = "a"
end)
try("modifier defaults", function()
	local m = Instance.new("PathfindingModifier")
	return m.Label, m.PassThrough
end)
try("link defaults", function()
	local l = Instance.new("PathfindingLink")
	return l.Label, l.IsBidirectional, l.Attachment0, l.Attachment1
end)
log("done")
