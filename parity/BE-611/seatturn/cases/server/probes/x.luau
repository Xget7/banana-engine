--! server
local RunService = game:GetService("RunService")
local made, cars = {}, {}
local function part(class, size, at)
  local p = Instance.new(class)
  p.Size, p.CFrame, p.Parent = size, at, workspace
  made[#made + 1] = p
  return p
end
local function weld(a, b)
  local w = Instance.new("WeldConstraint")
  w.Part0, w.Part1, w.Parent = a, b, a
end
local function car(o)
  local n = #cars
  local base = CFrame.new((n % 8) * 60, 1000 + math.floor(n / 8) * 40, 0)
  local body = part("Part", Vector3.new(4, 1, 14), base)
  local seat = part("VehicleSeat", Vector3.new(2, 1, 2), base * CFrame.new(0, 1, 0))
  weld(body, seat)
  local wheels = {}
  for _, wz in { -6, 6 } do
    for _, wx in { -1, 1 } do
      local axle = part("Part", Vector3.new(1, 1, 1), base * CFrame.new(wx * 2.5, 0, wz))
      weld(body, axle)
      local w = part("Part", Vector3.new(1, 4, 4), base * CFrame.new(wx * 3.5, 0, wz))
      w.Shape = Enum.PartType.Cylinder
      axle[wx == 1 and "RightSurface" or "LeftSurface"] = Enum.SurfaceType.Hinge
      axle:MakeJoints()
      wheels[#wheels + 1] = w
    end
  end
  seat.MaxSpeed, seat.Torque, seat.TurnSpeed = o.top or 8, o.torque or 1, o.turn or 1
  local a = Instance.new("Attachment")
  a.Parent = body
  local hold, turn = Instance.new("LinearVelocity"), Instance.new("AngularVelocity")
  hold.Attachment0, hold.ForceLimitsEnabled, hold.VectorVelocity, hold.Parent = a, false, Vector3.zero, body
  turn.Attachment0, turn.MaxTorque, turn.AngularVelocity, turn.Parent = a, math.huge, Vector3.new(0, o.yaw, 0), body
  cars[#cars + 1] = { o = o, seat = seat, wheels = wheels, hold = hold, rows = {} }
end
for _, c in {
  { 0, 1, 0, 1, 0 },
  { 0, 1, 0, 1, 0.1 }, { 0, 1, 0, 1, -2 }, { 9, 1, 0, 1, 0.3 },
  { 0, 1, 1, 1, 0 }, { 0, 1, 1, 1, 1.5 }, { 0, 1, 1, 3, 1.5 }, { 0, 0, 1, 1, 1.5 },
} do
  car({ v = c[1], throttle = c[2], steer = c[3], turn = c[4], yaw = c[5], spin = 40 })
end
task.wait(1)
local clock = part("Part", Vector3.one, CFrame.new(0, 5000, 200))
for _, c in cars do
  local look, right = c.seat.CFrame.LookVector, c.seat.CFrame.RightVector
  local go = look * -(c.o.v or 0) + right * (c.o.side or 0) + Vector3.new(0, c.o.up or 0, 0)
  c.seat.AssemblyLinearVelocity = go
  c.hold.VectorVelocity = go
  for _, w in c.wheels do
    w.AssemblyLinearVelocity = go
    w.AssemblyAngularVelocity = right * (c.o.spin or 0) + Vector3.new(0, c.o.yaw, 0)
  end
  c.seat.ThrottleFloat, c.seat.SteerFloat = c.o.throttle, c.o.steer or 0
end
local from = clock.AssemblyLinearVelocity.Y
for _, mark in { 0.05, 0.25 } do
  local t = 0
  while t < mark do
    RunService.Heartbeat:Wait()
    t = (from - clock.AssemblyLinearVelocity.Y) / workspace.Gravity
  end
  for _, c in cars do
    local right, r = c.seat.CFrame.RightVector, c.seat.AssemblyAngularVelocity
    local row = {}
    for i = 1, 2 do
      row[i] = (c.wheels[i].AssemblyAngularVelocity - r):Dot(right)
    end
    row.t, row.yaw = t, r.Y
    c.rows[#c.rows + 1] = row
  end
end
local whole
for _, c in cars do
  local o, p, q = c.o, c.rows[1], c.rows[2]
  local left, right = (q[1] - p[1]) / (q.t - p.t), (q[2] - p[2]) / (q.t - p.t)
  whole = whole or left
  log("BE-611 turn: yaw", o.yaw, "speed", o.v, "throttle", o.throttle, "steer", o.steer, "TurnSpeed", o.turn, "| wheels", string.format("%.1f %.1f", left / whole, right / whole))
end
for _, o in made do o:Destroy() end
log("done")
