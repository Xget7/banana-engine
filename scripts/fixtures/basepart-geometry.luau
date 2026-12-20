local part = Instance.new("Part")
part.Anchored = true
part.Size = Vector3.new(6, 4, 8)
local frame = CFrame.new(16, 34, -21) * CFrame.Angles(0.25, math.pi / 4, 0.5)
part.CFrame = frame
local function check(point, expected)
  local result = part:GetClosestPointOnSurface(frame * point)
  assert((result - frame * expected).Magnitude < 0.001, tostring(result))
end
check(Vector3.new(1, 1, 1), Vector3.new(1, 1, 1))
check(Vector3.new(-9, 11, 6), Vector3.new(-3, 2, 4))
local fixed = frame * Vector3.new(-3, 0, 0)
assert(part:Resize(Enum.NormalId.Right, 2))
assert(part.Size.X > 6 and part.Size.Y == 4 and part.Size.Z == 8)
assert((part.CFrame * Vector3.new(-part.Size.X / 2, 0, 0) - fixed).Magnitude < 0.001)
local before = part.Size
assert(not part:Resize(Enum.NormalId.Right, 0))
assert(part.Size == before)
part:Destroy()
local body = Instance.new("Part")
body.Size = Vector3.new(2, 4, 6)
local altitude = if game:GetService("RunService"):IsServer() then 200 else 300
body.CFrame = CFrame.new(5, altitude, 11) * CFrame.Angles(0, math.pi / 2, 0)
body.Parent = workspace
local mass = body:GetMass()
local acceleration = Vector3.new(1, -2, 3)
local velocity = Vector3.new(2, 1, -1)
-- World axes are Z, Y, X of this rotated uniform box.
local diagonal = Vector3.new(20, 40, 52) * (mass / 12)
local expected = diagonal * acceleration + velocity:Cross(diagonal * velocity)
local torque = body:AngularAccelerationToTorque(acceleration, velocity)
assert(
  (torque - expected).Magnitude < 0.002 * expected.Magnitude,
  tostring(torque) .. " vs " .. tostring(expected)
)
assert((body:TorqueToAngularAcceleration(torque, velocity) - acceleration).Magnitude < 0.001)
body:Destroy()
return true
