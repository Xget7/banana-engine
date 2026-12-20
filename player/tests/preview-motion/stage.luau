local player = game:GetService("Players").LocalPlayer
local rig = player.Character or player.CharacterAdded:Wait()
local animator = rig.Humanoid.Animator
local root = rig.HumanoidRootPart
local clip = rig.Animate[motion]:FindFirstChildOfClass("Animation")
local track = animator:LoadAnimation(clip)
track.Priority = Enum.AnimationPriority.Action
track.Looped = true
root.Anchored = true
local color = Color3.fromRGB
for _, child in rig:GetChildren() do
  if
    child:IsA("Accessory")
    or child:IsA("Clothing")
    or child:IsA("ShirtGraphic")
    or child:IsA("BodyColors")
  then
    child:Destroy()
  elseif child:IsA("BasePart") then
    local name = child.Name
    if name == "Head" or name:find("Hand") then
      child.Color = color(248, 248, 254)
    elseif name:find("Foot") then
      child.Color = color(244, 241, 223)
    elseif name:find("Leg") or name == "LowerTorso" then
      child.Color = color(50, 65, 89)
    else
      child.Color = color(255, 155, 60)
    end
  end
end
local function part(size, cf, tint)
  local obj = Instance.new("Part")
  obj.Anchored = true
  obj.CanCollide = false
  obj.Size = size
  obj.CFrame = cf
  obj.Color = tint
  obj.Material = Enum.Material.SmoothPlastic
  obj.Parent = workspace
  return obj
end

local lighting = game:GetService("Lighting")
lighting.Ambient = color(124, 126, 141)
lighting.OutdoorAmbient = color(149, 151, 168)
lighting.Brightness = 2
lighting.ClockTime = 14
lighting.GlobalShadows = true
local camera = workspace.CurrentCamera
camera.CameraType = Enum.CameraType.Scriptable
camera.FieldOfView = 30
local jump = motion == "jump"
local look = Vector3.new(0, jump and 4.68 or 3.75, 0)
local orbit =
  CFrame.Angles(0, math.rad(motion == "run" and 56 or motion == "wave" and -17 or 19), 0)
camera.CFrame = CFrame.lookAt(look + orbit * Vector3.new(0, 2.15, jump and -16.5 or -12.8), look)
part(Vector3.new(80, 1, 80), CFrame.new(0, 0.51, 0), color(26, 34, 46))
part(Vector3.new(80, 50, 1), orbit * CFrame.new(0, 16, 7), color(18, 24, 34))
local pedestal = CFrame.new(0, 1.02, 0) * CFrame.Angles(0, 0, math.pi / 2)
part(Vector3.new(0.08, 7.5, 7.5), pedestal, color(75, 122, 163)).Shape = Enum.PartType.Cylinder
part(Vector3.new(0.1, 7.38, 7.38), pedestal, color(49, 64, 79)).Shape = Enum.PartType.Cylinder
local lamp = part(Vector3.one, orbit * CFrame.new(0, 4.3, 4), color(255, 255, 255))
lamp.Transparency = 1
local light = Instance.new("PointLight")
light.Color = color(131, 185, 255)
light.Range = 10
light.Brightness = 1.6
light.Parent = lamp
while track.Length <= 0 do
  task.wait()
end
local cycles = motion == "run" and 3 or motion == "dance" and 2 or 1
track:Play(0, 1, 0)
local step = 0
local base = root.CFrame
game:GetService("RunService").PreAnimation:Connect(function()
  local phase = step / (2 * frames)
  if jump then
    local progress = math.clamp((phase - 0.15) / 0.65, 0, 1)
    root.CFrame = base + Vector3.new(0, 5 * progress * (1 - progress), 0)
    track:AdjustWeight(math.min(1, phase * 8, (1 - phase) * 5), 0)
  end
  track.TimePosition = (phase * cycles % 1) * track.Length
  step = (step + 1) % (2 * frames)
end)
print("STAGE READY", motion, clip.AnimationId, track.Length)
