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
local origin = V(5200, 900, -6100)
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
local function joined(kind, at, part)
  local hold = body(at + V(0, 8, 0), V(1, 1, 1), true, "Hold")
  local a0 = make("Attachment", hold)
  local a1 = make("Attachment", part)
  a0.WorldCFrame = CFrame.new(part.Position + V(0, 4, 0))
  a1.WorldCFrame = CFrame.new(part.Position + V(0, 4, 0))
  local props = { Attachment0 = a0, Attachment1 = a1 }
  if kind == "rope" then
    a0.WorldCFrame = CFrame.new(part.Position + V(0, 8, 0))
    a1.WorldCFrame = CFrame.new(part.Position)
    props.Length = 40
    make("RopeConstraint", part, props)
  elseif kind == "socket" then
    make("BallSocketConstraint", part, props)
  elseif kind == "slide along" then
    a0.WorldCFrame = CFrame.new(part.Position)
    a1.WorldCFrame = CFrame.new(part.Position)
    make("PrismaticConstraint", part, props)
  elseif kind == "slide across" then
    a0.WorldCFrame = CFrame.fromMatrix(part.Position, V(0, 1, 0), V(-1, 0, 0))
    a1.WorldCFrame = a0.WorldCFrame
    make("PrismaticConstraint", part, props)
  end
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
local terrain = workspace.Terrain
local filled = {}
local function ground(at)
  local cframe = CFrame.new(at)
  terrain:FillBlock(cframe, V(16, 8, 16), Enum.Material.Slate)
  table.insert(filled, cframe)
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
for _, how in { "freed", "moved" } do
  for _, depth in { 0.2, 1 } do
    local tag = how .. " " .. depth .. " "
    for _, kind in { "none", "rope", "socket", "slide along", "slide across" } do
      local at = cell()
      body(at, CUBE, true, "Wall")
      local into = at + V(2 - depth, 0, 0)
      local start = how == "freed" and into or at + V(4, 0, 0)
      local part = body(start, CUBE, true)
      if kind ~= "none" then
        joined(kind, start, part)
      end
      add(tag .. "joint " .. kind, { a = part, move = part, into = into, from = into, parts = { part }, how = how })
    end
    for _, target in { "wall", "floor" } do
      local at = cell()
      local into, start
      if target == "wall" then
        body(at, V(2, 8, 8), true, "Wall")
        into = at + V(2 - depth, 0, 0)
        start = at + V(5, 0, 0)
      else
        body(at, V(8, 1, 8), true, "Floor")
        into = at + V(0, 1.5 - depth, 0)
        start = at + V(0, 5, 0)
      end
      local root, head, model = character(how == "freed" and into or start)
      add(tag .. "character " .. target, { a = root, move = model, into = into, from = into, parts = { root, head }, how = how })
    end
    for _, face in { "top", "side" } do
      local at = origin + V((#rigs % 8) * 48, 0, math.floor(#rigs / 8) * 48)
      at = V(math.floor(at.X / 8) * 8, math.floor(at.Y / 8) * 8, math.floor(at.Z / 8) * 8)
      ground(at)
      local into, start
      if face == "top" then
        into = at + V(0, 5 - depth, 0)
        start = at + V(0, 10, 0)
      else
        into = at + V(9 - depth, 0, 0)
        start = at + V(13, 0, 0)
      end
      local part = body(how == "freed" and into or start, CUBE, true)
      add(tag .. "terrain " .. face, { a = part, move = part, into = into, from = into, parts = { part }, how = how })
    end
    for _, shape in { { "bar", "Default" }, { "ell", "Default" }, { "ell", "Box" }, { "ell", "Hull" }, { "ell", "PreciseConvexDecomposition" } } do
      local name, fidelity = shape[1], shape[2]
      for _, role in { "held", "free" } do
        local at = cell()
        local made, offset = union(at, name, Enum.CollisionFidelity[fidelity])
        if not made then
          continue
        end
        local spot
        if name == "bar" then
          spot = V(4 - depth, 0, 0)
        else
          spot = V(1, 2 - depth, 0)
        end
        if role == "held" then
          made.CFrame = goal(made, at + offset)
          local into = at + spot
          local start = how == "freed" and into or at + spot * 1 + (name == "bar" and V(3, 0, 0) or V(0, 4, 0))
          local part = body(start, CUBE, true)
          add(tag .. "union " .. name .. " " .. fidelity .. " held", { a = part, b = made, move = part, into = into, from = into, parts = { part }, how = how })
        else
          local wall = body(at + spot, CUBE, true, "Wall")
          local into = at + offset
          local start = how == "freed" and into or into - (name == "bar" and V(3, 0, 0) or V(0, 4, 0))
          made.CFrame = goal(made, start)
          add(tag .. "union " .. name .. " " .. fidelity .. " free", { a = made, b = wall, move = made, into = into, from = into, parts = { made }, how = how })
        end
      end
    end
  end
end
for _, one in rigs do
  for _, part in one.parts do
    float(part)
  end
end
for _ = 1, 3 do
  RunService.Heartbeat:Wait()
end
local function release(one)
  for _, part in one.parts do
    part.Anchored = false
  end
  if SERVER then
    for _, part in one.parts do
      part:SetNetworkOwner(nil)
    end
  end
end
for _, one in rigs do
  if one.how == "moved" then
    release(one)
  end
end
for _ = 1, 5 do
  RunService.Heartbeat:Wait()
end
for _, one in rigs do
  if one.how == "freed" then
    release(one)
  elseif one.move:IsA("Model") then
    one.move:PivotTo(CFrame.new(one.into))
  else
    one.move.CFrame = goal(one.move, one.into)
  end
end
local function xyz(v)
  return num(v.X, 3) .. " " .. num(v.Y, 3) .. " " .. num(v.Z, 3)
end
for frame = 1, 30 do
  RunService.Heartbeat:Wait()
  if frame == 2 or frame == 30 then
    for _, one in rigs do
      record(one.label, xyz(one.a.Position - one.from))
    end
  end
end
for _, one in rigs do
  record(one.label, "v " .. num(one.a.AssemblyLinearVelocity.Magnitude, 1))
end
for _, label in order do
  log("BE-407 kinds", label, table.concat(series[label], " | "))
end
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
for _, cframe in filled do
  terrain:FillBlock(cframe, V(16, 8, 16), Enum.Material.Air)
end
log("done")
