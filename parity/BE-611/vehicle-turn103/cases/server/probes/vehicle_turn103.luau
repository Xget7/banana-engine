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
        h.AngularVelocity = wx == -1 and o.left or o.right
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
for _, torque in { 1.5, 2, 3, 8 } do
  for _, steer in { 0, 1 } do
    kinds[#kinds + 1] = { name = "seat torque" .. torque .. " steer" .. steer, torque = torque, steer = steer }
  end
end
for _, m in { { 3.75, 3.75 }, { 7.5, 0 }, { 7.5, -7.5 }, { 7.5, 3.75 } } do
  kinds[#kinds + 1] = { name = "motor " .. m[1] .. " " .. m[2], motor = true, left = m[1], right = m[2], max = 1e6 }
end
for _, kind in kinds do
  kind.cars = {}
  for c = 1, 4 do
    car(kind)
    kind.cars[c] = cars[#cars]
  end
end
task.wait(2)
for _, c in cars do
  if not c.o.motor then
    c.seat.ThrottleFloat, c.seat.SteerFloat = 1, c.o.steer
  end
  c.from = c.seat.Position
  c.start = os.clock()
  c.travel, c.last = 0, c.seat.Position
  c.n, c.speed, c.yaw, c.left, c.right, c.up = 0, 0, 0, 0, 0, 1
end
local t = 0
while t < 10 do
  t += RunService.Heartbeat:Wait()
  for _, c in cars do
    local seat = c.seat
    local v, r = seat.AssemblyLinearVelocity, seat.AssemblyAngularVelocity
    local flat = Vector3.new(v.X, 0, v.Z).Magnitude
    local d = seat.Position - c.from
    if not c.reached and Vector3.new(d.X, 0, d.Z).Magnitude >= 20 then
      c.reached, c.reachSpeed = t, flat
    end
    c.up = math.min(c.up, seat.CFrame.UpVector.Y)
    if t > 4 then
      c.n += 1
      c.speed += flat
      c.yaw += r.Y
      local l, rr = 0, 0
      for _, w in c.wheels do
        local s = (w.part.AssemblyAngularVelocity - r):Dot(seat.CFrame.RightVector)
        if w.side == -1 then l += s / 2 else rr += s / 2 end
      end
      c.left += l
      c.right += rr
    end
  end
end
local function stat(kind, name, pick)
  local lo, hi, sum, n = math.huge, -math.huge, 0, 0
  for _, c in kind.cars do
    local v = pick(c)
    if v then
      lo, hi, sum, n = math.min(lo, v), math.max(hi, v), sum + v, n + 1
    end
  end
  if n == 0 then
    log("BE-611", kind.name, "|", name, "| none")
  else
    log("BE-611", kind.name, "|", name, "|", n, string.format("%.2f %.2f %.2f", lo, sum / n, hi))
  end
end
for _, kind in kinds do
  stat(kind, "time to 20", function(c) return c.reached end)
  stat(kind, "speed", function(c) return c.speed / c.n end)
  stat(kind, "yaw", function(c) return c.yaw / c.n end)
  stat(kind, "radius", function(c) return math.abs(c.yaw / c.n) > 0.05 and c.speed / math.abs(c.yaw) or nil end)
  stat(kind, "left spin", function(c) return c.left / c.n end)
  stat(kind, "right spin", function(c) return c.right / c.n end)
  stat(kind, "least up", function(c) return c.up end)
end
for _, o in made do o:Destroy() end
log("done")
