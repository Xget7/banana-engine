--! server
local RunService = game:GetService("RunService")
local made = {}
local function part(class, size, at, parent)
  local p = Instance.new(class)
  p.Size, p.CFrame = size, at
  p.Parent = parent
  made[#made + 1] = p
  return p
end
local function weld(a, b)
  local w = Instance.new("WeldConstraint")
  w.Part0, w.Part1, w.Parent = a, b, a
end
local cars = {}
local count = 0
local function car(o)
  count += 1
  local x, z = ((count - 1) % 8) * 260, math.floor((count - 1) / 8) * 260
  local floor = part("Part", Vector3.new(240, 1, 240), CFrame.new(x, 500, z), workspace)
  floor.Anchored = true
  local base = CFrame.new(x, 502.5, z)
  local body = part("Part", Vector3.new(4, 1, 14), base, workspace)
  local seat = part(o.motor and "Part" or "VehicleSeat", Vector3.new(2, 1, 2), base * CFrame.new(0, 1, 0), workspace)
  weld(body, seat)
  local wheels = {}
  for _, wz in { -6, 6 } do
    for _, wx in { -1, 1 } do
      local axle = part("Part", Vector3.new(1, 1, 1), base * CFrame.new(wx * 2.5, 0, wz), workspace)
      weld(body, axle)
      local w = part("Part", Vector3.new(1, 4, 4), base * CFrame.new(wx * 3.5, 0, wz), workspace)
      w.Shape = Enum.PartType.Cylinder
      if o.motor then
        local h = Instance.new("HingeConstraint")
        local a, b = Instance.new("Attachment"), Instance.new("Attachment")
        a.CFrame = CFrame.new(wx * 1, 0, 0)
        b.CFrame = CFrame.new(0, 0, 0)
        a.Parent, b.Parent = axle, w
        h.Attachment0, h.Attachment1 = a, b
        h.ActuatorType = Enum.ActuatorType.Motor
        h.MotorMaxTorque = o.max
        h.AngularVelocity = o.by == "axle" and (wz < 0 and o.left or o.right) or (wx == -1 and o.left or o.right)
        if o.free then h.ActuatorType = Enum.ActuatorType.None end
        h.Parent = axle
      else
        axle[wx == 1 and "RightSurface" or "LeftSurface"] = Enum.SurfaceType.Hinge
        axle:MakeJoints()
      end
      wheels[#wheels + 1] = { part = w, side = wx }
    end
  end
  if not o.motor then
    seat.MaxSpeed, seat.Torque, seat.TurnSpeed = 8, o.torque, 1
  end
  cars[#cars + 1] = { seat = seat, wheels = wheels, o = o }
end
local kinds = {}
for _, m in { { 1.875, 0 }, { 3.75, 0 }, { 7.5, 0 }, { 15, 0 }, { 7.5, 3.75 }, { 15, 7.5 }, { 7.5, 5.625 } } do
  kinds[#kinds + 1] = { name = "sides " .. m[1] .. " " .. m[2], motor = true, left = m[1], right = m[2], max = 1e6 }
  kinds[#kinds + 1] = { name = "axles " .. m[1] .. " " .. m[2], motor = true, by = "axle", left = m[1], right = m[2], max = 1e6 }
end
for _, v in { 10, 20, 40 } do
  for _, way in { "forward", "sideways" } do
    kinds[#kinds + 1] = { name = "locked " .. way .. " " .. v, motor = true, left = 0, right = 0, max = 1e6, slide = v, way = way }
  end
  kinds[#kinds + 1] = { name = "free sideways " .. v, motor = true, left = 0, right = 0, max = 0, free = true, slide = v, way = "sideways" }
end
for _, kind in kinds do
  car(kind)
  kind.car = cars[#cars]
end
task.wait(2)
for _, kind in kinds do
  local c = kind.car
  c.from = c.seat.Position
  c.n, c.speed, c.yaw = 0, 0, 0
  if kind.slide then
    local way = kind.way == "forward" and c.seat.CFrame.LookVector or c.seat.CFrame.RightVector
    for _, p in c.seat:GetConnectedParts(true) do
      p.AssemblyLinearVelocity = way * kind.slide
    end
    c.seat.AssemblyLinearVelocity = way * kind.slide
    for _, w in c.wheels do
      w.part.AssemblyLinearVelocity = way * kind.slide
    end
  end
end
local t = 0
while t < 8 do
  t += RunService.Heartbeat:Wait()
  for _, kind in kinds do
    local c = kind.car
    local seat = c.seat
    local v = seat.AssemblyLinearVelocity
    local flat = Vector3.new(v.X, 0, v.Z).Magnitude
    if t > 4 then
      c.n += 1
      c.speed += flat
      c.yaw += seat.AssemblyAngularVelocity.Y
    end
    if kind.slide and not c.stopped and flat < 0.5 then
      c.stopped = t
      local d = seat.Position - c.from
      c.distance = Vector3.new(d.X, 0, d.Z).Magnitude
    end
  end
end
for _, kind in kinds do
  local c = kind.car
  if kind.slide then
    log("BE-611", kind.name, "| stop time", c.stopped and string.format("%.2f", c.stopped) or "none", "distance", c.distance and string.format("%.2f", c.distance) or "none")
  else
    log("BE-611", kind.name, "| speed", string.format("%.2f", c.speed / c.n), "yaw", string.format("%.3f", c.yaw / c.n))
  end
end
for _, o in made do o:Destroy() end
log("done")
