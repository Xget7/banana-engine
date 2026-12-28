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
local function float(part)
  local at = make("Attachment", part)
  make("VectorForce", part, { Attachment0 = at, RelativeTo = Enum.ActuatorRelativeTo.World, ApplyAtCenterOfMass = true, Force = V(0, part.Mass * workspace.Gravity, 0) })
end
local function free(part)
  part.Anchored = false
  if SERVER then
    part:SetNetworkOwner(nil)
  end
end
local series, order = {}, {}
local function record(label, value)
  if not series[label] then
    series[label] = {}
    table.insert(order, label)
  end
  table.insert(series[label], value)
end
local origin = V(33000, 500, 33000)
local rigs, held, loose = {}, {}, {}
local function body(at, size)
  local part = make("Part", nil, { Size = size, Anchored = true, CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0, 0, 0), CFrame = CFrame.new(at) })
  part.Parent = workspace
  return part
end
local function rig(label, build)
  local at = origin + V((#rigs % 6) * 80, 0, math.floor(#rigs / 6) * 80)
  local watched = {}
  local function fixed(offset, size)
    body(at + offset, size)
  end
  local function moving(offset, size, name)
    local part = body(at + offset, size)
    table.insert(loose, part)
    if name then
      table.insert(watched, { name = name, part = part, from = at })
    end
    return part
  end
  build(fixed, moving)
  table.insert(rigs, { label = label, watched = watched })
end
local function tiles(fixed)
  for _, x in { -2, 2 } do
    for _, z in { -2, 2 } do
      fixed(V(x, 0, z), V(4, 1, 4))
    end
  end
end
local function weld(a, b)
  make("WeldConstraint", a, { Part0 = a, Part1 = b })
end
local function row(moving, count, y)
  local last
  for i = 1, count do
    local part = moving(V((i - (count + 1) / 2) * 2, y, 0), V(2, 2, 2), i == 1 and "first" or i == count and "last" or nil)
    if last then
      weld(last, part)
    end
    last = part
  end
end
for _, depth in { 0.1, 0.5 } do
  rig("tiles " .. depth, function(fixed, moving)
    tiles(fixed)
    moving(V(0, 1.5 - depth, 0), V(4, 2, 4), "block")
  end)
  rig("welded row of four " .. depth, function(fixed, moving)
    fixed(V(0, 0, 0), V(16, 1, 8))
    row(moving, 4, 1.5 - depth)
  end)
end
rig("welded row of eight 0.5", function(fixed, moving)
  fixed(V(0, 0, 0), V(24, 1, 8))
  row(moving, 8, 1)
end)
rig("welded row on tiles 0.5", function(fixed, moving)
  for i = 1, 4 do
    fixed(V((i - 2.5) * 2, 0, 0), V(2, 1, 4))
  end
  row(moving, 4, 1)
end)
rig("walls even", function(fixed, moving)
  fixed(V(-2.5, 0, 0), V(2, 8, 8))
  fixed(V(2.5, 0, 0), V(2, 8, 8))
  moving(V(0, 0, 0), V(4, 2, 2), "block")
end)
rig("walls uneven", function(fixed, moving)
  fixed(V(-2.5, 0, 0), V(2, 8, 8))
  fixed(V(2.8, 0, 0), V(2, 8, 8))
  moving(V(0, 0, 0), V(4, 2, 2), "block")
end)
rig("corner", function(fixed, moving)
  fixed(V(0, 0, 0), V(16, 1, 8))
  fixed(V(-2, 4, 0), V(2, 7, 8))
  moving(V(0.5 - 1, 1, 0), V(2, 2, 2), "block")
end)
rig("stack of two", function(fixed, moving)
  fixed(V(0, 0, 0), V(8, 1, 8))
  moving(V(0, 1, 0), V(2, 2, 2), "low")
  moving(V(0, 2.5, 0), V(2, 2, 2), "high")
end)
for _, part in loose do
  float(part)
end
for _ = 1, 3 do
  RunService.Heartbeat:Wait()
end
for _, part in loose do
  part.Anchored = false
end
if SERVER then
  for _, part in loose do
    part:SetNetworkOwner(nil)
  end
end
local steps = {}
for frame = 1, 60 do
  local dt = RunService.Heartbeat:Wait()
  table.insert(steps, num(dt * 240, 0))
  if frame <= 6 or frame == 15 or frame == 60 then
    for _, one in rigs do
      for _, seen in one.watched do
        local off = seen.part.Position - seen.from
        local speed = seen.part.AssemblyLinearVelocity
        local label = one.label .. " " .. seen.name
        record(label .. " x", num(off.X, 3))
        record(label .. " y", num(off.Y, 3))
        record(label .. " vx", num(speed.X, 2))
        record(label .. " vy", num(speed.Y, 2))
      end
    end
  end
end
log("BE-407 many steps", table.concat(steps, " "))
for _, label in order do
  log("BE-407 many", label, table.concat(series[label], " "))
end
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
log("done")
