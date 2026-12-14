-- Run on both sides. The server builds three things a Studio model slides with, high in the air where nothing
-- touches them: a cart a PrismaticConstraint's motor pushes to its limit, a platform a PrismaticConstraint's
-- servo lifts and holds, and a wheel a CylindricalConstraint turns about its inclined axis, the way a car's
-- wheel hangs. Three seconds later each side says where it sees them.
local RunService = game:GetService("RunService")
local side = RunService:IsServer() and "server" or "client"
local HIGH = 60
local UPRIGHT = CFrame.Angles(0, 0, math.rad(90))

local function part(name, at, size, anchored)
  local p = Instance.new("Part")
  p.Name = name
  p.Size = size
  p.CFrame = CFrame.new(at)
  p.Anchored = anchored
  p.CanCollide = false
  return p
end

-- A cube 3 studs over an anchored base, held to it by `class` through an attachment at the cube's center
-- turned `a1` and one in the same place on the base turned `a0`.
local function held(folder, name, class, x, a0, a1, props)
  local base = part(name .. "Base", Vector3.new(x, HIGH, -20), Vector3.new(4, 1, 4), true)
  local cube = part(name, Vector3.new(x, HIGH + 3, -20), Vector3.new(2, 2, 2), false)
  local on_base, on_cube = Instance.new("Attachment"), Instance.new("Attachment")
  on_base.CFrame = CFrame.new(0, 3, 0) * a0
  on_cube.CFrame = a1
  on_base.Parent, on_cube.Parent = base, cube
  local c = Instance.new(class)
  c.Name = name .. "Hold"
  c.Attachment0, c.Attachment1 = on_base, on_cube
  for key, value in props do
    c[key] = value
  end
  c.Parent = base
  base.Parent, cube.Parent = folder, folder
end

if side == "server" then
  local folder = Instance.new("Folder")
  folder.Name = "Sliding"
  held(folder, "Cart", "PrismaticConstraint", 0, CFrame.new(), CFrame.new(), {
    ActuatorType = Enum.ActuatorType.Motor,
    Velocity = 3,
    MotorMaxForce = 1e9,
    LimitsEnabled = true,
    LowerLimit = -1,
    UpperLimit = 6,
  })
  held(folder, "Platform", "PrismaticConstraint", 20, UPRIGHT, UPRIGHT, {
    ActuatorType = Enum.ActuatorType.Servo,
    TargetPosition = 5,
    Speed = 4,
    ServoMaxForce = 1e9,
  })
  held(folder, "Wheel", "CylindricalConstraint", -20, CFrame.new(), UPRIGHT, {
    InclinationAngle = 90,
    AngularActuatorType = Enum.ActuatorType.Motor,
    AngularVelocity = 2,
    MotorMaxTorque = 1e9,
  })
  folder.Parent = workspace
  task.wait(3)
  folder:SetAttribute("CartRead", folder.CartBase.CartHold.CurrentPosition)
  folder:SetAttribute("PlatformRead", folder.PlatformBase.PlatformHold.CurrentPosition)
  folder:SetAttribute("Done", true)
end

local folder = workspace:WaitForChild("Sliding")
if not folder:GetAttribute("Done") then
  folder:GetAttributeChangedSignal("Done"):Wait()
end
local function from(name, x)
  return folder:WaitForChild(name).Position - Vector3.new(x, HIGH + 3, -20)
end
local cart, platform, wheel = from("Cart", 0), from("Platform", 20), from("Wheel", -20)
local spin = folder.Wheel.AssemblyAngularVelocity
local cart_read, platform_read =
  folder:GetAttribute("CartRead"), folder:GetAttribute("PlatformRead")
print(
  string.format(
    "SLIDE %s cart slid %.2f to its limit, off its rail by %.3f, reads %.2f",
    side,
    cart.X,
    Vector3.new(0, cart.Y, cart.Z).Magnitude,
    cart_read
  )
)
print(
  string.format(
    "SLIDE %s platform rose %.2f, off its rail by %.3f, reads %.2f",
    side,
    platform.Y,
    Vector3.new(platform.X, 0, platform.Z).Magnitude,
    platform_read
  )
)
print(
  string.format(
    "SLIDE %s wheel turns %.2f a second about its axis, %.2f about the others, moved %.3f",
    side,
    spin.Y,
    Vector3.new(spin.X, 0, spin.Z).Magnitude,
    wheel.Magnitude
  )
)
local ok = math.abs(cart.X - 6) < 0.1
  and Vector3.new(0, cart.Y, cart.Z).Magnitude < 0.05
  and math.abs(cart_read - 6) < 0.1
  and math.abs(platform.Y - 5) < 0.1
  and Vector3.new(platform.X, 0, platform.Z).Magnitude < 0.05
  and math.abs(platform_read - 5) < 0.1
  and math.abs(spin.Y - 2) < 0.1
  and Vector3.new(spin.X, 0, spin.Z).Magnitude < 0.1
  and wheel.Magnitude < 0.05
print(`SLIDE {side} ok {ok}`)
