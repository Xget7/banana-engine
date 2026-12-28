local RunService = game:GetService("RunService")
local SERVER = RunService:IsServer()
local V = Vector3.new
local owned = {}
local function make(class, parent, props)
  local object = Instance.new(class)
  for key, value in props or {} do
    object[key] = value
  end
  object.Parent = parent
  table.insert(owned, object)
  return object
end
local function num(x, digits)
  local text = string.format("%." .. (digits or 3) .. "f", x)
  if string.match(text, "^%-0%.?0*$") then
    text = string.sub(text, 2)
  end
  return text
end
local series, order = {}, {}
local function record(label, value)
  if not series[label] then
    series[label] = {}
    table.insert(order, label)
  end
  table.insert(series[label], value)
end
local Y = 180
local CUBE = V(2, 2, 2)
local DEPTHS = { { "exact", 0 }, { "0.04", 0.04 }, { "0.2", 0.2 } }
local function part(at, size, anchored, density, friction, color)
  local p = make("Part", nil, { Size = size, Anchored = anchored, CustomPhysicalProperties = PhysicalProperties.new(density or 1, friction or 0.5, 0, friction == 0 and 100 or 1, 100), CFrame = CFrame.new(at) })
  p.Parent = workspace
  if not anchored and SERVER then
    p:SetNetworkOwner(nil)
  end
  return p
end
local function floor(x0, x1, z, top, friction)
  return part(V((x0 + x1) / 2, top - 0.5, z), V(x1 - x0, 1, 6), true, 1, friction)
end
local function made(x, z, depth)
  if depth == "fell" then
    return part(V(x, Y + 3, z), CUBE, false)
  end
  return part(V(x, Y + 1 - depth, z), CUBE, false)
end
local function tilt(p)
  local c = p.CFrame
  local best = math.max(math.abs(c.RightVector.Y), math.abs(c.UpVector.Y), math.abs(c.LookVector.Y))
  return math.deg(math.acos(math.min(best, 1)))
end
local function frames(n)
  for _ = 1, n do
    RunService.Heartbeat:Wait()
  end
end

local loads = {}
local lowers = { { "exact", 0 }, { "0.04", 0.04 }, { "0.2", 0.2 }, { "fell", "fell" } }
for i, lower in lowers do
  for j, density in { 1, 10, 100 } do
    local x, z = -150 + i * 12, -200 + j * 12
    floor(x - 4, x + 4, z, Y)
    table.insert(loads, { label = "load " .. lower[1] .. " x" .. density, a = made(x, z, lower[2]), density = density, x = x, z = z })
  end
end
frames(60)
for _, one in loads do
  one.b = part(V(one.x, one.a.Position.Y + 2, one.z), CUBE, false, one.density)
end
local at = 0
for _, tag in { 1, 10, 60, 300 } do
  frames(tag - at)
  at = tag
  for _, one in loads do
    record(one.label .. " lower", num(Y + 1 - one.a.Position.Y, 3))
    record(one.label .. " between", num(2 - (one.b.Position.Y - one.a.Position.Y), 3))
    if tag == 300 then
      record(one.label .. " rest", "v " .. num(one.a.AssemblyLinearVelocity.Magnitude, 1) .. " " .. num(one.b.AssemblyLinearVelocity.Magnitude, 1) .. " tilt " .. num(tilt(one.a), 1) .. " " .. num(tilt(one.b), 1))
    end
  end
end

local slides = {}
local lane = 0
for _, step in { { "flush", 0 }, { "step 0.03", 0.03 } } do
  for _, speed in { 10, 40 } do
    for _, depth in DEPTHS do
      lane += 1
      local z = -60 + lane * 9
      floor(-8, 0, z, Y, 0)
      floor(0, 40, z, Y + step[2], 0)
      local p = part(V(-5, Y + 1 - depth[2], z), CUBE, false, 1, 0)
      table.insert(slides, { label = "slide " .. step[1] .. " " .. speed .. " " .. depth[1], a = p, speed = speed, z = z, zones = {} })
    end
  end
end
frames(60)
for _, one in slides do
  one.start = Y + 1 - one.a.Position.Y
  one.a.AssemblyLinearVelocity = V(one.speed, 0, 0)
end
local live = #slides
while live > 0 do
  RunService.Heartbeat:Wait()
  live = 0
  for _, one in slides do
    local x = one.a.Position.X
    if x < 15 and not one.done then
      live += 1
      local zone = x < -1.5 and "before" or (x <= 1.5 and "on" or "after")
      local d, vy, t = Y + 1 - one.a.Position.Y, one.a.AssemblyLinearVelocity.Y, tilt(one.a)
      local z = one.zones[zone]
      if not z then
        z = { low = d, high = d, up = vy, down = vy, tilt = t }
        one.zones[zone] = z
      end
      z.low, z.high = math.min(z.low, d), math.max(z.high, d)
      z.up, z.down = math.max(z.up, vy), math.min(z.down, vy)
      z.tilt = math.max(z.tilt, t)
      one.vx = one.a.AssemblyLinearVelocity.X
      one.last = d
      one.frames = (one.frames or 0) + 1
      if one.frames > 600 then
        one.done = true
      end
    end
  end
end
for _, one in slides do
  record(one.label .. " start", num(one.start, 3))
  for _, zone in { "before", "on", "after" } do
    local z = one.zones[zone]
    if z then
      record(one.label .. " " .. zone .. " depth", num(z.low, 2) .. " " .. num(z.high, 2))
      record(one.label .. " " .. zone .. " vy", num(z.down, 1) .. " " .. num(z.up, 1))
      record(one.label .. " " .. zone .. " tilt", num(z.tilt, 0))
    end
  end
  record(one.label .. " end", "vx " .. num(one.vx, 0) .. " depth " .. num(one.last, 2))
end

local tips = {}
for i, depth in DEPTHS do
  local x, z = 80, -40 + i * 16
  part(V(x, Y - 0.5, z), V(24, 1, 10), true, 1, 2)
  local p = part(V(x, Y + 1 - depth[2], z), CUBE, false, 1, 2)
  table.insert(tips, { label = "tip " .. depth[1], a = p, x = x })
end
frames(60)
for _, one in tips do
  record(one.label .. " start", num(Y + 1 - one.a.Position.Y, 3))
  local attachment = make("Attachment", one.a, { Position = V(-1, 1, 0) })
  one.push = make("VectorForce", one.a, { Attachment0 = attachment, RelativeTo = Enum.ActuatorRelativeTo.World, ApplyAtCenterOfMass = false, Force = V(one.a.AssemblyMass * workspace.Gravity * 0.7, 0, 0) })
end
for _ = 1, 120 do
  RunService.Heartbeat:Wait()
  for _, one in tips do
    if one.push and tilt(one.a) > 30 and one.a.CFrame:VectorToWorldSpace(V(0, 1, 0)).Y < 0.71 then
      one.push:Destroy()
      one.push = nil
    end
  end
end
for _, one in tips do
  if one.push then
    one.push:Destroy()
  end
end
frames(180)
for _, one in tips do
  local up = one.a.CFrame.UpVector
  record(one.label .. " after", "depth " .. num(Y + 1 - one.a.Position.Y, 3) .. " tilt " .. num(tilt(one.a), 1) .. " turned " .. (up.Y < 0.7 and "yes" or "no") .. " v " .. num(one.a.AssemblyLinearVelocity.Magnitude, 1))
end
for _, label in order do
  log("BE-407 load", label, table.concat(series[label], " "))
end
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
log("done")
