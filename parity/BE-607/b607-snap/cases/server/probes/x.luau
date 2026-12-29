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
local function rig(label, spec)
  local at = V(0, 60, -400) + V((#rigs % 6) * 40, 0, math.floor(#rigs / 6) * -40)
  local arm = spec.arm or V(0, 4, 0)
  local hold = make("Part", workspace, { Size = V(1, 1, 1), Anchored = true, CanCollide = false, CFrame = CFrame.new(at + V(0, 12, 0)) })
  local part = make("Part", workspace, { Size = spec.size or V(2, 2, 2), Anchored = true, CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0, 0, 0), CFrame = CFrame.new(at) })
  local a0, a1 = make("Attachment", hold), make("Attachment", part)
  a0.WorldCFrame = CFrame.new(at + arm)
  a1.WorldCFrame = CFrame.new(at + arm)
  local c = make(spec.class or "BallSocketConstraint", part, { Attachment0 = a0, Attachment1 = a1 })
  if spec.gravity ~= true then
    local centre = make("Attachment", part)
    make("VectorForce", part, { Attachment0 = centre, RelativeTo = Enum.ActuatorRelativeTo.World, ApplyAtCenterOfMass = true, Force = V(0, part.Mass * workspace.Gravity, 0) })
  end
  table.insert(rigs, { label = label, part = part, at = at, by = spec.by, turn = spec.turn, spin = spec.spin, rows = {} })
end
for _, x in { 0.05, 0.2, 0.5, 1, 2.2, 4 } do rig("side " .. x, { by = V(-x, 0, 0) }) end
for _, y in { 0.5, 2 } do
  rig("up " .. y, { by = V(0, y, 0) })
  rig("down " .. y, { by = V(0, -y, 0) })
end
rig("side 1 arm 1", { by = V(-1, 0, 0), arm = V(0, 1, 0) })
rig("side 1 arm 0", { by = V(-1, 0, 0), arm = V(0, 0, 0) })
rig("side 1 arm 8", { by = V(-1, 0, 0), arm = V(0, 8, 0) })
rig("side 1 long", { by = V(-1, 0, 0), size = V(2, 8, 2) })
rig("diagonal 1", { by = V(-1, 0, -1) })
rig("turned 20", { by = V(0, 0, 0), turn = CFrame.Angles(0, 0, math.rad(20)) })
rig("side 1 gravity", { by = V(-1, 0, 0), gravity = true })
rig("side 1 hinge", { by = V(-1, 0, 0), class = "HingeConstraint" })
rig("side 2.2 hinge", { by = V(-2.2, 0, 0), class = "HingeConstraint" })
rig("side 1 moving", { by = V(-1, 0, 0), spin = true })
for _ = 1, 3 do RunService.Heartbeat:Wait() end
for _, r in rigs do
  r.part.Anchored = false
  r.part:SetNetworkOwner(nil)
end
for _ = 1, 8 do RunService.Heartbeat:Wait() end
for _, r in rigs do
  if r.spin then r.part.AssemblyLinearVelocity = V(3, 0, 0) end
  r.part.CFrame = CFrame.new(r.at + r.by) * (r.turn or CFrame.identity)
end
for f = 1, 60 do
  RunService.Heartbeat:Wait()
  if f <= 4 or f == 8 or f == 20 or f == 60 then
    for _, r in rigs do
      local d = r.part.Position - r.at
      local v, w = r.part.AssemblyLinearVelocity, r.part.AssemblyAngularVelocity
      local _, angle = r.part.CFrame:ToAxisAngle()
      table.insert(r.rows, string.format("%d: %s %s %s a %s v %s w %s", f, n(d.X), n(d.Y), n(d.Z), n(math.deg(angle)), n(v.Magnitude), n(w.Magnitude)))
    end
  end
end
for _, r in rigs do
  for _, row in r.rows do log("SNAP", r.label, "|", row) end
end
for i = #owned, 1, -1 do pcall(owned[i].Destroy, owned[i]) end
log("done")
