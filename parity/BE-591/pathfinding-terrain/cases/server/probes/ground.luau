local Service = game:GetService("PathfindingService")
local T = workspace.Terrain
local V = Vector3.new
local M = Enum.Material
local BASE = V(400, 200, 400)
local owned = {}

local function lane(i)
	return BASE + V((i % 5) * 128, 0, math.floor(i / 5) * 96)
end
local function fill(o, x0, x1, y0, y1, z0, z1, material)
	T:FillBlock(CFrame.new(o + V((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2)), V(x1 - x0, y1 - y0, z1 - z0), material)
end
local function floor(o, x0, x1, z0, z1, material)
	fill(o, x0, x1, -8, 0, z0, z1, material or M.Grass)
end
local function part(o, x0, x1, y0, y1, z0, z1)
	local p = Instance.new("Part")
	p.Anchored = true
	p.Size = V(x1 - x0, y1 - y0, z1 - z0)
	p.CFrame = CFrame.new(o + V((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2))
	p.Material = M.Plastic
	p.Parent = workspace
	owned[#owned + 1] = p
	return p
end
local function num(x)
	local s = string.format("%.2f", x)
	return if tonumber(s) == 0 then "0.00" else s
end
local function points(o, list)
	local shown = {}
	for i, w in list do
		local p = w.Position - o
		shown[i] = num(p.X) .. "," .. num(p.Y) .. "," .. num(p.Z) .. " " .. w.Action.Name .. " " .. (if w.Label == "" then "-" else w.Label)
	end
	return table.concat(shown, "|")
end
local function walk(name, o, a, b, args)
	local ok, why = pcall(function()
		local path = Service:CreatePath(args)
		path:ComputeAsync(o + a, o + b)
		local list = path:GetWaypoints()
		log("BE-002", name, path.Status.Name, #list, points(o, list))
	end)
	if not ok then
		log("BE-002", name, "ERROR", why)
	end
end
local function far(extra)
	local args = { WaypointSpacing = math.huge, AgentCanJump = false }
	for k, v in extra or {} do
		args[k] = v
	end
	return args
end
local down = RaycastParams.new()
down.FilterType = Enum.RaycastFilterType.Include
down.FilterDescendantsInstances = { T }
local function heights(name, o, list)
	local shown = {}
	for i, at in list do
		local h = workspace:Raycast(o + V(at[1], 60, at[2]), V(0, -90, 0), down)
		shown[i] = at[1] .. " " .. at[2] .. " " .. (if h then num(h.Position.Y - o.Y) .. " " .. h.Material.Name else "nil")
	end
	log("BE-002", name, "surface", table.concat(shown, "|"))
end

local index = 0
local function next_lane()
	local o = lane(index)
	index += 1
	return o
end

local flat = next_lane()
floor(flat, -32, 32, -16, 16)

local ANGLES = { 30, 45, 55, 65, 75, 85 }
local slopes = {}
for _, angle in ANGLES do
	local o = next_lane()
	local run = math.max(4, math.floor(16 / math.tan(math.rad(angle)) / 4 + 0.5) * 4)
	floor(o, -32, 32, -12, 12)
	fill(o, 8, 32, 0, 16, -12, 12, M.Grass)
	T:FillWedge(CFrame.new(o + V(8 - run / 2, 8, 0)) * CFrame.Angles(0, math.pi / 2, 0), V(24, 16, run), M.Grass)
	slopes[#slopes + 1] = { angle = angle, o = o, run = run }
end

local steps = {}
for _, height in { 1, 4 } do
	local o = next_lane()
	floor(o, -32, 32, -12, 12)
	fill(o, 0, 32, 0, height, -12, 12, M.Grass)
	steps[#steps + 1] = { height = height, o = o }
end

local wall = next_lane()
floor(wall, -32, 32, -24, 24)
fill(wall, -4, 4, 0, 16, -24, 8, M.Rock)

local tunnels = {}
for _, gap in { 8, 4 } do
	local o = next_lane()
	floor(o, -32, 32, -24, 24)
	fill(o, -8, 8, 0, 16, -24, 24, M.Rock)
	fill(o, -8, 8, 0, gap, -4, 4, M.Air)
	tunnels[#tunnels + 1] = { gap = gap, o = o }
end

local river = next_lane()
floor(river, -32, -8, -16, 16)
floor(river, 8, 32, -16, 16)
fill(river, -8, 8, -16, -8, -16, 16, M.Ground)
fill(river, -8, 8, -8, 0, -16, 16, M.Water)

local pool = next_lane()
floor(pool, -32, 32, -32, 32)
fill(pool, -8, 8, -8, 0, -16, 16, M.Water)
fill(pool, -8, 8, -16, -8, -16, 16, M.Ground)

local patches = {}
for _, name in { "Sand", "Mud" } do
	local o = next_lane()
	floor(o, -32, 32, -32, 32)
	floor(o, -8, 8, -12, 12, M[name])
	patches[#patches + 1] = { name = name, o = o }
end

local seams = {}
for _, rise in { 0, 1 } do
	local o = next_lane()
	floor(o, -32, 0, -12, 12)
	part(o, 0, 32, -8 + rise, rise, -12, 12)
	seams[#seams + 1] = { rise = rise, o = o }
end

local edit = next_lane()
floor(edit, -32, 32, -24, 24)

task.wait(5)

heights("flat", flat, { { 0, 0 }, { 14, 6 } })
walk("flat spacing default", flat, V(-24, 3, 0), V(24, 3, 0), { AgentCanJump = false })
walk("flat spacing huge", flat, V(-24, 3, 0), V(24, 3, 6), far())
walk("flat jumping", flat, V(-24, 3, -6), V(24, 3, 6), far({ AgentCanJump = true }))
walk("flat off the edge", flat, V(-24, 3, 0), V(60, 3, 0), far())

for _, s in slopes do
	local name = "slope " .. s.angle
	heights(name, s.o, { { -20, 0 }, { 8 - s.run + 1, 0 }, { math.floor(8 - s.run / 2), 0 }, { 7, 0 }, { 20, 0 } })
	walk(name .. " up", s.o, V(-24, 3, 0), V(24, 19, 0), far())
	walk(name .. " down", s.o, V(24, 19, 0), V(-24, 3, 0), far())
	walk(name .. " up spaced", s.o, V(-24, 3, 0), V(24, 19, 0), { AgentCanJump = false })
	walk(name .. " up jumping", s.o, V(-24, 3, 0), V(24, 19, 0), far({ AgentCanJump = true }))
end

for _, s in steps do
	local name = "step " .. s.height
	heights(name, s.o, { { -12, 0 }, { -2, 0 }, { 0, 0 }, { 2, 0 }, { 12, 0 } })
	for _, jump in { false, true } do
		walk(name .. " up jump " .. tostring(jump), s.o, V(-24, 3, 0), V(24, 3 + s.height, 0), far({ AgentCanJump = jump }))
		walk(name .. " down jump " .. tostring(jump), s.o, V(24, 3 + s.height, 0), V(-24, 3, 0), far({ AgentCanJump = jump }))
	end
end

walk("wall around", wall, V(-24, 3, 0), V(24, 3, 0), far())
walk("wall around radius 4", wall, V(-24, 3, 0), V(24, 3, 0), far({ AgentRadius = 4 }))
walk("wall jumping", wall, V(-24, 3, 0), V(24, 3, 0), far({ AgentCanJump = true }))

for _, t in tunnels do
	local name = "tunnel " .. t.gap
	heights(name, t.o, { { -16, 0 }, { 0, 0 }, { 0, 12 } })
	walk(name .. " through", t.o, V(-24, 3, 0), V(24, 3, 0), far())
	walk(name .. " across", t.o, V(-24, 3, 16), V(24, 3, 16), far())
	walk(name .. " low agent", t.o, V(-24, 3, 0), V(24, 3, 0), far({ AgentHeight = 3 }))
end

local waters = {
	{ "none", {} },
	{ "1", { Water = 1 } },
	{ "2", { Water = 2 } },
	{ "20", { Water = 20 } },
	{ "inf", { Water = math.huge } },
}
for _, scene in { { "river", river }, { "pool", pool } } do
	heights(scene[1], scene[2], { { -12, 0 }, { 0, 0 }, { 12, 0 } })
	for _, w in waters do
		walk(scene[1] .. " water " .. w[1], scene[2], V(-24, 3, 0), V(24, 3, 0), far({ Costs = w[2] }))
	end
	walk(scene[1] .. " jumping", scene[2], V(-24, 3, 0), V(24, 3, 0), far({ AgentCanJump = true }))
	walk(scene[1] .. " end in water", scene[2], V(-24, 3, 0), V(0, 1, 0), far())
end

for _, p in patches do
	local name = "patch " .. p.name
	heights(name, p.o, { { -12, 0 }, { 0, 0 } })
	for _, c in { { "none", nil }, { "1", 1 }, { "2", 2 }, { "4", 4 }, { "16", 16 }, { "inf", math.huge } } do
		walk(name .. " cost " .. c[1], p.o, V(-24, 3, 0), V(24, 3, 0), far({ Costs = if c[2] then { [p.name] = c[2] } else {} }))
	end
	walk(name .. " grass 8", p.o, V(-24, 3, 0), V(24, 3, 0), far({ Costs = { Grass = 8 } }))
	walk(name .. " end inside", p.o, V(-24, 3, 0), V(0, 3, 0), far({ Costs = { [p.name] = math.huge } }))
end

for _, s in seams do
	local name = "seam " .. s.rise
	walk(name .. " to part", s.o, V(-24, 3, 0), V(24, 3 + s.rise, 0), far())
	walk(name .. " to terrain", s.o, V(24, 3 + s.rise, 0), V(-24, 3, 0), far())
	walk(name .. " to part jumping", s.o, V(-24, 3, 0), V(24, 3 + s.rise, 0), far({ AgentCanJump = true }))
	walk(name .. " to part spaced", s.o, V(-24, 3, 0), V(24, 3 + s.rise, 0), { AgentCanJump = false })
end

do
	local o = edit
	local path = Service:CreatePath({ AgentCanJump = false })
	path:ComputeAsync(o + V(-24, 3, 0), o + V(24, 3, 0))
	local events = {}
	local first = path.Blocked:Connect(function(i)
		events[#events + 1] = "Blocked " .. i
	end)
	local second = path.Unblocked:Connect(function(i)
		events[#events + 1] = "Unblocked " .. i
	end)
	log("BE-002", "edit before", path.Status.Name, #path:GetWaypoints(), points(o, path:GetWaypoints()))
	local function after(name)
		task.wait(3)
		log("BE-002", "edit " .. name, path.Status.Name, path:CheckOcclusionAsync(1), #events, table.concat(events, "|"))
		table.clear(events)
	end
	fill(o, 12, 16, 0, 8, 12, 20, M.Rock)
	after("block far from the path")
	fill(o, 0, 4, 0, 12, -8, 8, M.Rock)
	after("block on the path")
	walk("edit new path around", o, V(-24, 3, 0), V(24, 3, 0), far())
	fill(o, 0, 4, 0, 12, -8, 8, M.Air)
	after("block removed")
	fill(o, -12, -8, -8, 0, -24, 24, M.Air)
	after("trench under the path")
	walk("edit path over trench", o, V(-24, 3, 0), V(24, 3, 0), far())
	fill(o, -12, -8, -8, 0, -24, 24, M.Grass)
	after("trench filled")
	first:Disconnect()
	second:Disconnect()
end

for _, p in owned do
	p:Destroy()
end
for i = 0, index - 1 do
	local o = lane(i)
	T:FillRegion(Region3.new(o - V(64, 32, 48), o + V(64, 64, 48)), 4, M.Air)
end
log("done")
