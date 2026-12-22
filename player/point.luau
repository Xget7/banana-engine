local players = game:GetService("Players")
local input = game:GetService("UserInputService")
local frames = game:GetService("RunService")
local aim = Instance.new("BindableEvent")
aim.Name = "CityPoint"
aim.Parent = game:GetService("ReplicatedStorage")

local params = RaycastParams.new()
local function excludeCharacters()
  local ignore = {}
  for _, player in players:GetPlayers() do
    if player.Character then
      table.insert(ignore, player.Character)
    end
  end
  params.FilterDescendantsInstances = ignore
end

local function cast(x, y)
  local camera = workspace.CurrentCamera
  if not camera then
    return
  end
  local ray = camera:ViewportPointToRay(x, y)
  return workspace:Raycast(ray.Origin, ray.Direction * 1000, params)
end

local function segment(object)
  local twins = 0
  for _, sibling in object.Parent:GetChildren() do
    if sibling.Name == object.Name then
      twins += 1
    end
    if sibling == object then
      break
    end
  end
  return twins > 1 and object.Name .. "#" .. twins or object.Name
end
local function unitPath(part)
  local names = {}
  local object = part
  while object.Parent and object.Parent ~= workspace do
    table.insert(names, 1, segment(object))
    object = object.Parent
  end
  table.insert(names, 1, object.Name)
  if object:GetAttribute("BananaUnit") then
    return "Workspace/" .. table.concat(names, "/")
  end
end

local function disk(name, color)
  local part = Instance.new("Part")
  part.Name = name
  part.Shape = Enum.PartType.Cylinder
  part.Material = Enum.Material.Neon
  part.Color = color
  part.Anchored = true
  part.CanCollide = false
  part.CanTouch = false
  part.CanQuery = false
  part.CastShadow = false
  return part
end

local white, red = Color3.fromRGB(255, 255, 255), Color3.fromRGB(255, 69, 58)
local rim = disk("PointRim", white)
local center = disk("PointCenter", Color3.fromRGB(29, 30, 33))
local target = Instance.new("Attachment")
target.Parent = center
local function beam(width, opacity)
  local line = Instance.new("Beam")
  line.FaceCamera = true
  line.Width0 = width
  line.Width1 = width * 0.65
  line.LightEmission = 1
  line.Transparency = NumberSequence.new(1 - opacity)
  line.Attachment1 = target
  line.Parent = center
  return line
end
local core = beam(0.065, 1)
local halo = beam(0.2, 0.2)
local source
local function attach()
  local character = players.LocalPlayer.Character
  local hand = character
    and (
      character:FindFirstChild("RightHand")
      or character:FindFirstChild("Right Arm")
      or character:FindFirstChild("HumanoidRootPart")
    )
  if source and source.Parent ~= hand then
    source:Destroy()
    source = nil
  end
  if hand and not source then
    source = Instance.new("Attachment")
    source.Position = Vector3.new(0, -hand.Size.Y * 0.42, 0)
    source.Parent = hand
    core.Attachment0 = source
    halo.Attachment0 = source
  end
end
local function hide()
  if rim.Parent then
    rim.Parent = nil
    center.Parent = nil
  end
end

local selecting = false
local function preview()
  local mouse = input:GetMouseLocation()
  local hit = cast(mouse.X, mouse.Y)
  if not hit then
    return hide()
  end
  local normal = hit.Normal
  local across = math.abs(normal.Y) > 0.95 and Vector3.zAxis or Vector3.yAxis
  local frame = CFrame.fromMatrix(hit.Position, normal, across:Cross(normal).Unit)
  attach()
  local diameter = math.clamp(hit.Distance * 0.046, 0.3, 3)
  rim.Size = Vector3.new(0.025, diameter, diameter)
  center.Size = Vector3.new(0.025, diameter * 0.75, diameter * 0.75)
  rim.CFrame = frame * CFrame.new(0.02, 0, 0)
  center.CFrame = frame * CFrame.new(0.04, 0, 0)
  local allowed = normal.Y >= 0.85
  if selecting then
    allowed = unitPath(hit.Instance) ~= nil
  end
  local color = allowed and white or red
  if not rim.Parent or rim.Color ~= color then
    rim.Color = color
    core.Color = ColorSequence.new(color)
    halo.Color = core.Color
  end
  if not rim.Parent then
    rim.Parent = workspace
    center.Parent = workspace
  end
end

local connection
aim.Event:Connect(function(id, x, y)
  if connection then
    connection:Disconnect()
    connection = nil
    hide()
    if source then
      source:Destroy()
      source = nil
    end
  end
  if not id then
    return
  end
  excludeCharacters()
  if id == 0 then
    selecting = x == true
    connection = frames.RenderStepped:Connect(preview)
    return
  end
  local hit = cast(x, y)
  local result = "miss"
  if hit then
    local path = unitPath(hit.Instance)
    if path then
      print("CITY_OBJECT " .. id .. " " .. path)
    end
    local p = hit.Position
    result = hit.Normal.Y >= 0.85 and string.format("%.4f %.4f %.4f", p.X, p.Y, p.Z) or "steep"
  end
  print("CITY_POINT " .. id .. " " .. result)
end)
