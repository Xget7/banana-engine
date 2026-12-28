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
local origin = V(31000, 500, 31000)
local rigs = {}
local function body(at, size, density, shape)
  local part = make("Part", nil, { Size = size, Anchored = true, CustomPhysicalProperties = PhysicalProperties.new(density, 0, 0, 0, 0), CFrame = CFrame.new(at) })
  if shape then
    part.Shape = shape
  end
  part.Parent = workspace
  return part
end
local function rig(label, spec)
  local at = origin + V((#rigs % 8) * 120, 0, math.floor(#rigs / 8) * 120)
  local sizeA = spec.sizeA or V(spec.size or 2, spec.size or 2, spec.size or 2)
  local sizeB = spec.sizeB or V(spec.size or 2, spec.size or 2, spec.size or 2)
  local axis = spec.axis or "X"
  local unit = axis == "X" and V(1, 0, 0) or V(0, 1, 0)
  local apart = (sizeA[axis] + sizeB[axis]) / 2 - spec.depth
  local a = body(at, sizeA, spec.densityA or 1)
  local b = body(at + unit * apart, sizeB, spec.density or 1, spec.shape)
  table.insert(rigs, { label = label, a = a, b = b, spec = spec, unit = unit, axis = axis, full = (sizeA[axis] + sizeB[axis]) / 2 })
end
for _, depth in { 0.02, 0.04, 0.06, 0.1, 0.2, 0.5, 1, 1.9 } do
  rig("depth " .. depth, { depth = depth })
end
for _, size in { 0.2, 1, 8, 32 } do
  rig("size " .. size .. " tenth", { size = size, depth = size * 0.1 })
  rig("size " .. size .. " half", { size = size, depth = size * 0.5 })
end
for _, density in { 0.01, 100 } do
  rig("density " .. density, { depth = 0.5, density = density })
end
rig("both free equal", { depth = 0.5, free = true })
rig("both free ten to one", { depth = 0.5, free = true, densityA = 10 })
rig("both free size 8", { size = 8, depth = 2, free = true })
rig("small into big", { sizeA = V(16, 16, 16), sizeB = V(1, 1, 1), depth = 0.5 })
rig("big into small", { sizeA = V(1, 1, 1), sizeB = V(16, 16, 16), depth = 0.5 })
rig("thin plate", { sizeA = V(0.2, 4, 4), sizeB = V(0.2, 4, 4), depth = 0.1 })
rig("long on long", { sizeA = V(2, 2, 16), sizeB = V(2, 2, 16), depth = 0.5 })
rig("up floated", { axis = "Y", depth = 0.5 })
rig("up heavy", { axis = "Y", depth = 0.5, gravity = true })
rig("up heavy shallow", { axis = "Y", depth = 0.1, gravity = true })
rig("ball depth half", { depth = 0.5, shape = Enum.PartType.Ball })
rig("ball depth one", { depth = 1, shape = Enum.PartType.Ball })
for _, one in rigs do
  if not one.spec.gravity then
    float(one.b)
  end
  if one.spec.free then
    float(one.a)
  end
end
for _ = 1, 3 do
  RunService.Heartbeat:Wait()
end
for _, one in rigs do
  free(one.b)
  if one.spec.free then
    free(one.a)
  end
end
local steps = {}
for frame = 1, 60 do
  local dt = RunService.Heartbeat:Wait()
  table.insert(steps, num(dt * 240, 0))
  if frame <= 6 or frame == 15 or frame == 60 then
    for _, one in rigs do
      local off = one.b.Position - one.a.Position
      local across = off - one.unit * off:Dot(one.unit)
      record(one.label .. " left", num(one.full - off:Dot(one.unit), 4))
      record(one.label .. " across", num(across.Magnitude, 4))
      record(one.label .. " va", num(one.a.AssemblyLinearVelocity:Dot(one.unit), 3))
      record(one.label .. " vb", num(one.b.AssemblyLinearVelocity:Dot(one.unit), 3))
    end
  end
end
log("BE-407 overlap steps", table.concat(steps, " "))
for _, label in order do
  log("BE-407 overlap", label, table.concat(series[label], " "))
end
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
log("done")
