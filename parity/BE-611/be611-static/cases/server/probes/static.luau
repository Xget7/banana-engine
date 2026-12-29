--! server
local RunService = game:GetService("RunService")
local made = {}
local function part(size, at, parent)
  local p = Instance.new("Part")
  p.Size, p.CFrame = size, at
  p.Parent = parent
  made[#made + 1] = p
  return p
end
local kinds = {}
local kinds = {}
for _, spin in { 0, 5, 10 } do
  for _, angle in { 0, 30, 60, 90, 180 } do
    kinds[#kinds + 1] = { s = spin, angle = angle }
  end
end
for _, angle in { 0, 45 } do
  kinds[#kinds + 1] = { s = 0, angle = angle, block = true }
end
for i, k in kinds do
  local x, z = ((i - 1) % 6) * 200, math.floor((i - 1) / 6) * 200
  local floor = part(Vector3.new(160, 1, 160), CFrame.new(x, 500, z), workspace)
  floor.Anchored = true
  local base = CFrame.new(x, 502.5, z)
  local wheel = part(Vector3.new(1, 4, 4), base, workspace)
  wheel.Shape = Enum.PartType.Cylinder
  local hub = part(Vector3.new(2, 2, 2), base * CFrame.new(-2, 0, 0), workspace)
  hub.CanCollide = false
  local a, b = Instance.new("Attachment"), Instance.new("Attachment")
  a.CFrame = CFrame.new(2, 0, 0)
  a.Parent, b.Parent = hub, wheel
  local h = Instance.new("HingeConstraint")
  h.Attachment0, h.Attachment1 = a, b
  h.ActuatorType = Enum.ActuatorType.Motor
  h.MotorMaxTorque = 1e7
  h.AngularVelocity = 0
  h.Parent = hub
  local o = Instance.new("Attachment")
  o.Parent = hub
  local keep = Instance.new("AlignOrientation")
  keep.Mode = Enum.OrientationAlignmentMode.OneAttachment
  keep.Attachment0 = o
  keep.RigidityEnabled = true
  keep.CFrame = hub.CFrame.Rotation
  keep.Parent = hub
  k.wheel, k.hub, k.motor = wheel, hub, h
end
local forward = Vector3.new(0, 0, -1)
local right = Vector3.new(1, 0, 0)
for _, k in kinds do
  if k.block then
    k.motor:Destroy()
    k.wheel.Shape = Enum.PartType.Block
    local w = Instance.new("WeldConstraint")
    w.Part0, w.Part1, w.Parent = k.hub, k.wheel, k.hub
  end
end
task.wait(1.5)
for _, k in kinds do
  if not k.block then k.motor.AngularVelocity = -k.s end
end
task.wait(3)
local function read(k)
  local m, n = k.hub.Mass, k.wheel.Mass
  return (k.hub.AssemblyLinearVelocity * m + k.wheel.AssemblyLinearVelocity * n) / (m + n)
end
for _, k in kinds do
  k.dir = forward * math.cos(math.rad(k.angle)) + right * math.sin(math.rad(k.angle))
  k.weight = (k.hub.Mass + k.wheel.Mass) * workspace.Gravity
  k.from = read(k)
  k.parts = {}
  for _, p in { k.hub, k.wheel } do
    local a = Instance.new("Attachment")
    a.Parent = p
    local v = Instance.new("VectorForce")
    v.Attachment0, v.RelativeTo, v.ApplyAtCenterOfMass = a, Enum.ActuatorRelativeTo.World, true
    v.Parent = p
    k.parts[#k.parts + 1] = { v, p.Mass * workspace.Gravity }
  end
  k.series = {}
end
for step = 0, 40 do
  local f = 0.1 + step * 0.0125
  for _, k in kinds do
    if not k.done then
      for _, p in k.parts do p[1].Force = k.dir * p[2] * f end
    end
  end
  for _ = 1, 8 do RunService.Heartbeat:Wait() end
  for _, k in kinds do
    local d = read(k) - k.from
    if not k.done then
      table.insert(k.series, string.format("%.2f", d:Dot(k.dir)))
      if d.Magnitude > 1 then
        k.done = f
        for _, p in k.parts do p[1].Force = Vector3.zero end
      end
    end
  end
end
for _, k in kinds do
  log("BE-611 static", k.block and "block" or "wheel", "spin", k.s, "angle", k.angle, "breaks", k.done and string.format("%.4f", k.done) or "none")
  log("BE-611 static", k.block and "block" or "wheel", "spin", k.s, "angle", k.angle, "series", table.concat(k.series, " "))
end
for _, o in made do o:Destroy() end
log("done")
