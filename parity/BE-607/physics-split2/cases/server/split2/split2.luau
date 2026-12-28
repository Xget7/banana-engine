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
local origin = V(-3100, 1500, 2700)
local rigs = {}
local function body(at, size, density)
  local part = make("Part", nil, { Size = size, Anchored = true, CustomPhysicalProperties = PhysicalProperties.new(density, 0, 0, 0, 0), CFrame = CFrame.new(at) })
  part.Parent = workspace
  return part
end
local function cell()
  local n = #rigs
  return origin + V((n % 8) * 60, 0, math.floor(n / 8) * 60)
end
local CUBE = V(2, 2, 2)
local AXES = { x = V(1, 0, 0), y = V(0, 1, 0), z = V(0, 0, 1) }
local function freed(label, one)
  local at = cell()
  local axis = one.axis or "x"
  local n = AXES[axis]
  local sa, sb = one.sa or CUBE, one.sb or CUBE
  local apart = (sa:Dot(n) + sb:Dot(n)) / 2 - 1
  local aside = one.aside or V(0, 0, 0)
  local a = body(at, sa, one.da or 1)
  local b = body(at + n * apart + aside, sb, one.db or 1)
  table.insert(rigs, { label = label, a = a, b = b, pa = a.Position, pb = b.Position, turns = one.aside ~= nil })
end
for _, r in { 1, 2, 3, 5, 10, 30, 100 } do
  freed("density 1:" .. r, { db = r })
end
freed("density 10:1", { da = 10 })
freed("density 0.1:1", { da = 0.1 })
freed("density 10:100", { da = 10, db = 100 })
freed("size 4x2x2", { sb = V(4, 2, 2) })
freed("size 2x4x2", { sb = V(2, 4, 2) })
freed("size 2x2x4", { sb = V(2, 2, 4) })
freed("size 4x4x4", { sb = V(4, 4, 4) })
freed("density 1:8", { db = 8 })
freed("size 8x2x2", { sb = V(8, 2, 2) })
freed("size 10x10x10", { sb = V(10, 10, 10) })
freed("equal 4x4x4", { sb = V(4, 4, 4), db = 0.125 })
freed("equal 4x2x2", { sb = V(4, 2, 2), db = 0.5 })
freed("equal 2x4x4", { sb = V(2, 4, 4), db = 0.25 })
freed("equal 1.5", { sa = V(1.5, 1.5, 1.5), da = 8 / 3.375 })
freed("equal 8x2x2", { sb = V(8, 2, 2), db = 0.25 })
for _, axis in { "y", "z" } do
  for _, r in { 1, 2, 10 } do
    freed(axis .. " 1:" .. r, { axis = axis, db = r })
  end
  freed(axis .. " 10:1", { axis = axis, da = 10 })
end
for _, r in { 1, 10 } do
  freed("aside y 0.5 1:" .. r, { aside = V(0, 0.5, 0), db = r })
  freed("aside y 0.8 1:" .. r, { aside = V(0, 0.8, 0), db = r })
  freed("aside yz 0.5 1:" .. r, { aside = V(0, 0.5, 0.5), db = r })
  freed("aside big 1:" .. r, { sb = V(4, 4, 4), db = r / 8, aside = V(0, 1, 1) })
end
local function welded(part, to)
  local tail = body(part.Position + (to or V(0, 0, 2)), CUBE, part.CustomPhysicalProperties.Density)
  make("WeldConstraint", part, { Part0 = part, Part1 = tail })
  float(tail)
  return tail
end
local function pair(label, which, to)
  local at = cell()
  local a = body(at, CUBE, 1)
  local b = body(at + V(1, 0, 0), CUBE, 1)
  local tail = welded(which == "a" and a or b, to)
  table.insert(rigs, { label = label, a = a, b = b, pa = a.Position, pb = b.Position, tail = tail })
end
pair("welded a 2:1", "a")
pair("welded b 1:2", "b")
pair("welded in line a 2:1", "a", V(-2, 0, 0))
pair("welded in line b 1:2", "b", V(2, 0, 0))
local moved = {}
local function scripted(label, one)
  local at = cell()
  local side = one.side or 1
  local far = at + V(4 * side, 0, 0)
  local goal = CFrame.new(at + V(side, 0, 0))
  local still, mover
  if one.first then
    mover = body(far, CUBE, one.dm or 1)
    still = body(at, CUBE, one.ds or 1)
  else
    still = body(at, CUBE, one.ds or 1)
    mover = body(far, CUBE, one.dm or 1)
  end
  local rig = { label = label, a = still, b = mover, pa = still.Position, pb = goal.Position, how = one.how, goal = goal, rest = one.rest or 10 }
  if one.weld then
    rig.tail = welded(one.weld == "mover" and mover or still)
  end
  table.insert(rigs, rig)
  table.insert(moved, rig)
end
for _, rest in { 60, 180 } do
  scripted("rest " .. rest .. " equal", { rest = rest })
  scripted("rest " .. rest .. " light 1:2", { rest = rest, ds = 2 })
  scripted("rest " .. rest .. " light 1:10", { rest = rest, ds = 10 })
  scripted("rest " .. rest .. " heavy 10:1", { rest = rest, dm = 10 })
end
scripted("asleep created", { rest = 180, how = "created" })
scripted("asleep unanchored", { rest = 180, how = "late" })
scripted("equal anchored", { how = "anchored" })
scripted("equal fresh", { how = "fresh" })
scripted("equal both", { rest = 1, how = "both" })
for _, one in rigs do
  float(one.a)
  float(one.b)
end
for _ = 1, 3 do
  RunService.Heartbeat:Wait()
end
local function unanchor(parts)
  for _, part in parts do
    part.Anchored = false
  end
  if SERVER then
    for _, part in parts do
      part:SetNetworkOwner(nil)
    end
  end
end
local function release(one)
  unanchor({ one.a, one.b, one.tail })
end
for left = 180, 1, -1 do
  for _, one in moved do
    if one.rest == left then
      if one.how == "created" or one.how == "late" then
        unanchor({ one.a })
      elseif one.how ~= "anchored" and one.how ~= "fresh" then
        release(one)
      end
    end
  end
  RunService.Heartbeat:Wait()
end
local function shift(one)
  if one.how == "anchored" then
    one.b.CFrame = one.goal
    release(one)
  elseif one.how == "fresh" then
    release(one)
    one.b.CFrame = one.goal
  elseif one.how == "late" then
    one.b.CFrame = one.goal
    unanchor({ one.b })
  elseif one.how == "created" then
    local part = make("Part", nil, { Size = CUBE, Anchored = false, CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0, 0, 0), CFrame = one.goal })
    float(part)
    part.Parent = workspace
    one.b = part
  elseif one.how == "both" then
    one.a.CFrame = one.a.CFrame + V(0.5, 0, 0)
    one.b.CFrame = one.goal + V(0.5, 0, 0)
    one.pa = one.a.Position
    one.pb = one.b.Position
  else
    one.b.CFrame = one.goal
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
local function xyz(v)
  return num(v.X, 4) .. " " .. num(v.Y, 4) .. " " .. num(v.Z, 4)
end
for _, one in rigs do
  if not one.goal then
    release(one)
  end
end
for _, one in moved do
  shift(one)
end
for frame = 1, 30 do
  RunService.Heartbeat:Wait()
  if frame == 2 or frame == 30 then
    for _, one in rigs do
      record(one.label .. " a", xyz(one.a.Position - one.pa))
      record(one.label .. " b", xyz(one.b.Position - one.pb))
      if one.turns and frame == 30 then
        record(one.label .. " a turn", xyz(one.a.Orientation))
        record(one.label .. " b turn", xyz(one.b.Orientation))
      end
    end
  end
end
for _, label in order do
  log("BE-407 split2", label, table.concat(series[label], " | "))
end
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
log("done")
