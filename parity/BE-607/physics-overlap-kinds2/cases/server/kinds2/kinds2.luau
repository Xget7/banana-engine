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
local origin = V(-7200, 900, 6300)
local rigs = {}
local CUBE = V(2, 2, 2)
local function body(at, size, anchored, name)
  local p = make("Part", nil, { Name = name or "Part", Size = size, Anchored = anchored, CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0, 1, 1), CFrame = CFrame.new(at) })
  p.Parent = workspace
  return p
end
local function cell()
  local n = #rigs
  return origin + V((n % 8) * 48, 0, math.floor(n / 8) * 48)
end
local function add(label, rig)
  rig.label = label
  table.insert(rigs, rig)
  return rig
end
local function character(at)
  local model = make("Model", nil, {})
  local root = body(at, V(2, 2, 1), true, "HumanoidRootPart")
  local head = body(at + V(0, 1.5, 0), V(1, 1, 1), true, "Head")
  root.Parent = model
  head.Parent = model
  make("WeldConstraint", root, { Part0 = root, Part1 = head })
  make("Humanoid", model, {})
  model.PrimaryPart = root
  model.Parent = workspace
  return root, head, model
end
local function union(at, shape, fidelity)
  local base, other
  if shape == "bar" then
    base = body(at, CUBE, true)
    other = body(at + V(2, 0, 0), CUBE, true)
  else
    base = body(at, V(4, 2, 2), true)
    other = body(at + V(-1, 2, 0), CUBE, true)
  end
  local ok, made = pcall(base.UnionAsync, base, { other }, fidelity)
  if not ok then
    base.Parent = nil
    other.Parent = nil
    return nil
  end
  local offset = made.Position - base.Position
  base.Parent = nil
  other.Parent = nil
  made.Name = "Union"
  made.Anchored = true
  made.UsePartColor = true
  made.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0, 1, 1)
  made.Parent = workspace
  table.insert(owned, made)
  return made, offset
end
local function goal(part, to)
  return CFrame.new(to) * part.CFrame.Rotation
end
for _, depth in { 0.02, 0.04, 0.06, 0.5 } do
  local tag = depth .. " "
  for _, shape in { "bar", "ell" } do
    local at = cell()
    local made, offset = union(at, shape, Enum.CollisionFidelity.Default)
    made.CFrame = goal(made, at + offset)
    local into = at + (shape == "bar" and V(4 - depth, 0, 0) or V(1, 2 - depth, 0))
    local part = body(into, CUBE, true)
    add(tag .. "union " .. shape .. " arm", { a = part, from = into, parts = { part } })
  end
  local at = cell()
  local made, offset = union(at, "ell", Enum.CollisionFidelity.Default)
  made.CFrame = goal(made, at + offset)
  local into = at + V(3 - depth, 0, 0)
  local part = body(into, CUBE, true)
  add(tag .. "union ell end", { a = part, from = into, parts = { part } })
  at = cell()
  body(at, V(2, 8, 8), true, "Wall")
  into = at + V(2 - depth, 0, 0)
  local root, head = character(into)
  add(tag .. "character wall", { a = root, from = into, parts = { root, head } })
end
for _, depth in { 0.2, 1 } do
  local tag = depth .. " "
  local at = cell()
  local made, offset = union(at, "ell", Enum.CollisionFidelity.Default)
  made.CFrame = goal(made, at + offset)
  local into = at + V(1, 2 - depth, 0)
  local part = body(into, CUBE, true)
  add(tag .. "union ell freepair", { a = part, b = made, from = into, other = made.Position, parts = { part, made } })
  at = cell()
  local block = body(at, V(2, 8, 8), true, "Block")
  into = at + V(2 - depth, 0, 0)
  local root, head = character(into)
  add(tag .. "character freepair", { a = root, b = block, from = into, other = at, parts = { root, head, block } })
end
for _, one in rigs do
  for _, part in one.parts do
    float(part)
  end
end
for _ = 1, 3 do
  RunService.Heartbeat:Wait()
end
for _, one in rigs do
  for _, part in one.parts do
    part.Anchored = false
  end
  if SERVER then
    for _, part in one.parts do
      part:SetNetworkOwner(nil)
    end
  end
end
local function xyz(v)
  return num(v.X, 3) .. " " .. num(v.Y, 3) .. " " .. num(v.Z, 3)
end
for frame = 1, 30 do
  RunService.Heartbeat:Wait()
  if frame == 2 or frame == 30 then
    for _, one in rigs do
      record(one.label .. " a", xyz(one.a.Position - one.from))
      if one.b then
        record(one.label .. " b", xyz(one.b.Position - one.other))
      end
    end
  end
end
for _, one in rigs do
  record(one.label .. " a", "v " .. num(one.a.AssemblyLinearVelocity.Magnitude, 1) .. " mass " .. num(one.a.AssemblyMass, 2) .. (one.b and " other " .. num(one.b.AssemblyMass, 2) or ""))
end
for _, label in order do
  log("BE-407 kinds2", label, table.concat(series[label], " | "))
end
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
log("done")
