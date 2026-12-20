local rgb = Color3.fromRGB
local vec = Vector3.new
local range = NumberRange.new
local key = NumberSequenceKeypoint.new
local seq = NumberSequence.new
local gradient = ColorSequence.new

local function camera()
  local view = workspace.CurrentCamera
  view.CameraType = Enum.CameraType.Scriptable
  view.CFrame = CFrame.new(80, 20, 12)
  view.FieldOfView = 45
end

camera()
game:GetService("RunService").RenderStepped:Connect(camera)

local bloom = Instance.new("BloomEffect")
bloom.Intensity = 1.1
bloom.Size = 36
bloom.Threshold = 0.65
bloom.Parent = game:GetService("Lighting")

local function holder(y, width, height, depth, z)
  local part = Instance.new("Part")
  part.Anchored = true
  part.CanCollide = false
  part.Size = vec(width, height, depth)
  part.CFrame = CFrame.new(80, 20 + y, z or 0)
  part.Transparency = 1
  part.Parent = workspace
  return part
end

local backdrop = holder(0, 50, 50, 1, -8)
backdrop.Color = rgb(13, 16, 26)
backdrop.Material = Enum.Material.SmoothPlastic
backdrop.Transparency = 0

local function particles(part, texture, properties)
  local emitter = Instance.new("ParticleEmitter")
  emitter.Texture = "rbxasset://textures/" .. texture
  emitter.LightEmission = 1
  emitter.Speed = range(0)
  for name, value in pairs(properties) do
    emitter[name] = value
  end
  emitter.Parent = part
end
