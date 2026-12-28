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
local origin = V(39000, 500, 39000)
local rigs = {}
local function body(at, density)
  local part = make("Part", nil, { Size = V(2, 2, 2), Anchored = true, CustomPhysicalProperties = PhysicalProperties.new(density, 0, 0, 0, 0), CFrame = CFrame.new(at) })
  part.Parent = workspace
  return part
end
for _, ratio in { { 1, 1 }, { 1, 10 }, { 10, 1 }, { 1, 2 } } do
  for _, depth in { 0.2, 0.5, 1 } do
    for _, first in { "a", "b" } do
      local at = origin + V((#rigs % 6) * 60, 0, math.floor(#rigs / 6) * 60)
      local a = body(at, ratio[1])
      local b = body(at + V(2 - depth, 0, 0), ratio[2])
      table.insert(rigs, { label = table.concat({ ratio[1], ratio[2], tostring(depth), first }, " "), at = at, a = a, b = b, depth = depth, first = first })
    end
  end
end
for _, one in rigs do
  float(one.a)
  float(one.b)
end
for _ = 1, 3 do
  RunService.Heartbeat:Wait()
end
for _, one in rigs do
  if one.first == "a" then
    free(one.a)
    free(one.b)
  else
    free(one.b)
    free(one.a)
  end
end
for frame = 1, 30 do
  RunService.Heartbeat:Wait()
  if frame == 1 or frame == 2 or frame == 30 then
    for _, one in rigs do
      record(one.label .. " a", num(one.a.Position.X - one.at.X, 3))
      record(one.label .. " b", num(one.b.Position.X - one.at.X - (2 - one.depth), 3))
    end
  end
end
for _, label in order do
  log("BE-407 split", label, table.concat(series[label], " "))
end
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
log("done")
