-- Run on both sides. The server builds three things a Studio model moves with, high in the air where nothing
-- touches them: a platform an AlignPosition lifts and an AlignOrientation turns, a block a LinearVelocity
-- slides, and a block a rigid AlignPosition pins to a post. Three seconds later each side says where it sees them.
local RunService = game:GetService("RunService")
local side = RunService:IsServer() and "server" or "client"
local HIGH = 60

local function part(name, at, size, anchored)
  local p = Instance.new("Part")
  p.Name = name
  p.Size = size
  p.CFrame = CFrame.new(at)
  p.Anchored = anchored
  p.CanCollide = false
  return p
end

local function constraint(class, on, props)
  local a = Instance.new("Attachment")
  a.Parent = on
  local c = Instance.new(class)
  c.Attachment0 = a
  for name, value in props do
    c[name] = value
  end
  c.Parent = on
  return c
end

if side == "server" then
  local folder = Instance.new("Folder")
  folder.Name = "Aligned"

  local lift = part("Lift", Vector3.new(0, HIGH, -20), Vector3.new(4, 1, 4), false)
  constraint("AlignPosition", lift, {
    Mode = Enum.PositionAlignmentMode.OneAttachment,
    Position = Vector3.new(0, HIGH + 10, -20),
    MaxForce = 1e6,
    Responsiveness = 20,
  })
  constraint("AlignOrientation", lift, {
    Mode = Enum.OrientationAlignmentMode.OneAttachment,
    CFrame = CFrame.Angles(0, math.rad(90), 0),
    MaxTorque = 1e6,
    Responsiveness = 20,
  })
  lift.Parent = folder

  local slider = part("Slider", Vector3.new(20, HIGH, -20), Vector3.new(2, 2, 2), false)
  constraint("LinearVelocity", slider, { VectorVelocity = Vector3.new(0, 0, -4), MaxForce = 1e6 })
  slider.Parent = folder

  local post = part("Post", Vector3.new(-20, HIGH, -20), Vector3.new(1, 1, 1), true)
  local hook = Instance.new("Attachment")
  hook.Parent = post
  post.Parent = folder
  local pin = part("Pin", Vector3.new(-20, HIGH - 6, -26), Vector3.new(2, 2, 2), false)
  constraint("AlignPosition", pin, { Attachment1 = hook, RigidityEnabled = true })
  pin.Parent = folder

  folder.Parent = workspace
  local began = os.clock()
  task.wait(3)
  folder:SetAttribute("Seconds", os.clock() - began)
end

local folder = workspace:WaitForChild("Aligned")
if not folder:GetAttribute("Seconds") then
  folder:GetAttributeChangedSignal("Seconds"):Wait()
end
local lift, slider, pin, post =
  folder:WaitForChild("Lift"),
  folder:WaitForChild("Slider"),
  folder:WaitForChild("Pin"),
  folder:WaitForChild("Post")
local rise = lift.Position.Y - HIGH
local turn =
  math.deg(math.acos(math.clamp(lift.CFrame.RightVector:Dot(Vector3.new(0, 0, -1)), -1, 1)))
local speed = slider.AssemblyLinearVelocity
local slid = slider.Position - Vector3.new(20, HIGH, -20)
local off = (pin.Position - post.Position).Magnitude
print(string.format("ALIGN %s lift rose %.2f turned off by %.1f", side, rise, turn))
print(
  string.format(
    "ALIGN %s slider at %.2f a second, slid %.2f, fell %.2f",
    side,
    -speed.Z,
    -slid.Z,
    -slid.Y
  )
)
print(string.format("ALIGN %s pin %.3f from its post", side, off))
local ok = math.abs(rise - 10) < 0.2
  and turn < 2
  and math.abs(speed.Z + 4) < 0.2
  and -slid.Z > 10
  and math.abs(slid.Y) < 0.2
  and off < 0.1
print(`ALIGN {side} ok {ok}`)
