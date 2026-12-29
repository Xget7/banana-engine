local RunService = game:GetService("RunService")
local V = Vector3.new
local owned, rigs = {}, {}
local function make(class, parent, props)
  local o = Instance.new(class)
  for k, v in props or {} do o[k] = v end
  o.Parent = parent
  table.insert(owned, o)
  return o
end
local function n(x) return (string.gsub(string.format("%.3f", x), "^%-0%.000$", "0.000")) end
local plain = PhysicalProperties.new(1, 0, 0, 0, 0)
local function block(at, size, held)
  local part = make("Part", workspace, { Size = size or V(2, 2, 2), Anchored = true, CanCollide = false, CustomPhysicalProperties = plain, CFrame = CFrame.new(at) })
  if not held then
    local centre = make("Attachment", part)
    make("VectorForce", part, { Attachment0 = centre, RelativeTo = Enum.ActuatorRelativeTo.World, ApplyAtCenterOfMass = true, Force = V(0, part.Mass * workspace.Gravity, 0) })
  end
  return part
end
local function tie(class, a, b, at, props)
  local a0, a1 = make("Attachment", a), make("Attachment", b)
  a0.WorldCFrame = CFrame.new(at)
  a1.WorldCFrame = CFrame.new(at)
  props = props or {}
  props.Attachment0, props.Attachment1 = a0, a1
  return make(class, a, props)
end
local function add(label, parts, by, turn)
  local starts = {}
  for i, p in parts do starts[i] = p.CFrame end
  table.insert(rigs, { label = label, parts = parts, starts = starts, by = by, turn = turn, rows = {} })
end
local function place(i) return V(-100, 60, -600) + V((i % 6) * 40, 0, math.floor(i / 6) * -40) end
for i, by in { 0.2, 1, 2.2 } do
  local at = place(i - 1)
  local a, b = block(at), block(at + V(0, 6, 0))
  tie("BallSocketConstraint", a, b, at + V(0, 3, 0))
  add("pair " .. by, { a, b }, V(-by, 0, 0))
end
do
  local at = place(3)
  local a, b = block(at), block(at + V(0, 6, 0), V(4, 4, 4))
  tie("BallSocketConstraint", a, b, at + V(0, 3, 0))
  add("pair heavy", { a, b }, V(-1, 0, 0))
end
do
  local at = place(4)
  local a, b, c = block(at), block(at + V(0, 6, 0)), block(at + V(0, 12, 0))
  tie("BallSocketConstraint", a, b, at + V(0, 3, 0))
  tie("BallSocketConstraint", b, c, at + V(0, 9, 0))
  add("chain end", { a, b, c }, V(-1, 0, 0))
end
do
  local at = place(5)
  local a, b, c = block(at), block(at + V(0, 6, 0)), block(at + V(0, 12, 0))
  tie("BallSocketConstraint", a, b, at + V(0, 3, 0))
  tie("BallSocketConstraint", b, c, at + V(0, 9, 0))
  add("chain middle", { b, a, c }, V(-1, 0, 0))
end
do
  local at = place(6)
  local a, b = block(at, V(6, 1, 8)), nil
  local parts = { a }
  for _, x in { -4, 4 } do
    for _, z in { -3, 3 } do
      b = block(at + V(x, 0, z), V(1, 2, 2))
      tie("HingeConstraint", a, b, at + V(x, 0, z))
      table.insert(parts, b)
    end
  end
  add("car body", parts, V(0, 0, -2))
end
for k, class in { "PrismaticConstraint", "CylindricalConstraint", "UniversalConstraint", "PlaneConstraint" } do
  for j, by in { V(-1, 0, 0), V(0, -1, 0) } do
    local at = place(6 + (k - 1) * 2 + j)
    local hold, a = block(at + V(0, 12, 0), V(1, 1, 1), true), block(at)
    tie(class, hold, a, at + V(0, 4, 0))
    add(string.gsub(class, "Constraint", "") .. (j == 1 and " x" or " y"), { a, hold }, by)
    rigs[#rigs].held = hold
  end
end
do
  local at = place(15)
  local hold, a = block(at + V(0, 12, 0), V(1, 1, 1), true), block(at)
  tie("HingeConstraint", hold, a, at + V(0, 4, 0))
  add("hinge turned", { a, hold }, V(0, 0, 0), CFrame.Angles(0, 0, math.rad(20)))
  rigs[#rigs].held = hold
end
for _ = 1, 3 do RunService.Heartbeat:Wait() end
for _, r in rigs do
  for _, p in r.parts do
    if p ~= r.held then p.Anchored = false end
  end
  for _, p in r.parts do
    if p ~= r.held then p:SetNetworkOwner(nil) end
  end
end
for _ = 1, 8 do RunService.Heartbeat:Wait() end
for _, r in rigs do r.parts[1].CFrame = (r.starts[1] + r.by) * (r.turn or CFrame.identity) end
for f = 1, 60 do
  RunService.Heartbeat:Wait()
  if f == 1 or f == 2 or f == 4 or f == 60 then
    for _, r in rigs do
      for i, p in r.parts do
        if p ~= r.held then
          local d = p.Position - r.starts[i].Position
          local _, angle = (r.starts[i]:Inverse() * p.CFrame):ToAxisAngle()
          table.insert(r.rows, string.format("%d.%d: %s %s %s a %s v %s w %s", f, i, n(d.X), n(d.Y), n(d.Z), n(math.deg(angle)), n(p.AssemblyLinearVelocity.Magnitude), n(p.AssemblyAngularVelocity.Magnitude)))
        end
      end
    end
  end
end
for _, r in rigs do
  for _, row in r.rows do log("SNAP", r.label, "|", row) end
end
for i = #owned, 1, -1 do pcall(owned[i].Destroy, owned[i]) end
log("done")
