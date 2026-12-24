local players = game:GetService("Players")
local input = game:GetService("UserInputService")
local frames = game:GetService("RunService")
local aim = Instance.new("BindableEvent")
aim.Name = "CityPoint"
aim.Parent = game:GetService("ReplicatedStorage")

local mark = Instance.new("BindableEvent")
mark.Name = "CityMarks"
mark.Parent = aim.Parent
local beacon = Instance.new("BindableEvent")
beacon.Name = "CityBeacon"
beacon.Parent = aim.Parent
local found, marks, spots, placed = {}, {}, {}, {}
local disk
mark.Event:Connect(function(...)
  for _, outline in marks do
    outline:Destroy()
  end
  marks = {}
  for _, id in { ... } do
    local object = found[id]
    if object and object.Parent then
      local outline = Instance.new("Highlight")
      outline.Adornee = object
      outline.FillColor = Color3.fromRGB(255, 255, 255)
      outline.FillTransparency = 0.8
      outline.Parent = workspace
      table.insert(marks, outline)
    end
  end
end)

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

local function oneLine(name)
  return (string.gsub(name, "%c", " "))
end

local function builtObject(part)
  local object = part
  while object.Parent and object.Parent ~= workspace do
    object = object.Parent
  end
  return object:GetAttribute("BananaUnit") and object or nil
end

function disk(name, color)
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

local selecting, grounding = false, false
local function flat(normal)
  return normal.Y >= (grounding and 0.5 or 0.85)
end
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
  local allowed = flat(normal)
  if selecting then
    allowed = builtObject(hit.Instance) ~= nil or grounding and allowed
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
    selecting, grounding = x == true, y == true
    connection = frames.RenderStepped:Connect(preview)
    return
  end
  local hit = cast(x, y)
  local result = "miss"
  if hit then
    spots[id] = CFrame.fromMatrix(
      hit.Position,
      hit.Normal,
      (math.abs(hit.Normal.Y) > 0.95 and Vector3.zAxis or Vector3.yAxis):Cross(hit.Normal).Unit
    )
    table.insert(placed, id)
    if #placed > 8 then
      spots[table.remove(placed, 1)] = nil
    end
    print("CITY_NAMED " .. id .. " " .. oneLine(hit.Instance.Name))
    local object = builtObject(hit.Instance)
    if object then
      found[id] = object
      print("CITY_OBJECT " .. id .. " Workspace/" .. oneLine(object.Name))
    end
    local p = hit.Position
    result = flat(hit.Normal) and string.format("%.4f %.4f %.4f", p.X, p.Y, p.Z) or "steep"
  end
  print("CITY_POINT " .. id .. " " .. result)
end)

local shown
local function clear()
  if not shown then
    return
  end
  frames:UnbindFromRenderStep("CityBeacon")
  shown:Destroy()
  shown = nil
end
local function column(anchor, low, high, color, opacity)
  local line = Instance.new("Beam")
  line.FaceCamera = true
  line.LightEmission = 1
  line.Color = ColorSequence.new(color)
  line.Transparency = NumberSequence.new({
    NumberSequenceKeypoint.new(0, 1 - opacity),
    NumberSequenceKeypoint.new(0.7, 1 - opacity),
    NumberSequenceKeypoint.new(1, 1),
  })
  line.Attachment0 = low
  line.Attachment1 = high
  line.Parent = anchor
  return line
end
beacon.Event:Connect(function(id)
  clear()
  local frame = id and spots[id]
  if not frame then
    return
  end
  local model = Instance.new("Model")
  model.Name = "PointBeacon"
  local anchor = disk("Foot", white)
  anchor.Transparency = 1
  anchor.Size = Vector3.one * 0.05
  anchor.CFrame = CFrame.new(frame.Position)
  anchor.Parent = model
  local low = Instance.new("Attachment")
  low.Parent = anchor
  local high = Instance.new("Attachment")
  high.Position = Vector3.new(0, 400, 0)
  high.Parent = anchor
  low.CFrame = CFrame.fromMatrix(Vector3.zero, Vector3.yAxis, -Vector3.xAxis)
  local glow = Color3.fromRGB(77, 157, 224)
  local lines = {}
  for _, layer in { { 21, 0.03 }, { 17, 0.04 }, { 13, 0.07 }, { 9, 0.17 } } do
    table.insert(lines, { column(anchor, low, high, glow, layer[2]), layer[1] })
  end
  table.insert(lines, { column(anchor, low, high, Color3.fromRGB(255, 255, 250), 1), 6 })
  local function round(color, pixels, clear)
    local part = disk("Ring", color)
    part.Transparency = clear
    part.Parent = model
    return { part, pixels }
  end
  local plate = round(Color3.fromRGB(150, 153, 158), 25, 0.15)
  plate[1].CFrame = frame * CFrame.new(0.02, 0, 0)
  local halo = round(Color3.fromRGB(56, 60, 70), 16, 0.45)
  local dot = round(Color3.fromRGB(150, 152, 158), 10, 0)
  model.Parent = workspace
  shown = model
  local said
  frames:BindToRenderStep("CityBeacon", Enum.RenderPriority.Last.Value, function()
    local camera = workspace.CurrentCamera
    local view = camera.ViewportSize
    local pixel = 2
      * math.tan(math.rad(camera.FieldOfView) / 2)
      / view.Y
      * (camera.CFrame.Position - frame.Position).Magnitude
    local look = camera.CFrame.LookVector
    local depth = math.max((frame.Position - camera.CFrame.Position):Dot(look), 0.1)
    local reach = look.Y < 0 and math.min(400, depth * 0.9 / -look.Y) or 400
    local height = reach - 7 * pixel
    local taper = math.clamp((depth + reach * look.Y) / depth, 0.05, 3)
    high.CFrame = CFrame.fromMatrix(Vector3.new(0, reach, 0), Vector3.yAxis, -Vector3.xAxis)
    local forward = math.min(11 * pixel, depth * taper / 2)
    low.Position = Vector3.new(0, 7 * pixel, 0)
    for _, line in lines do
      line[1].CurveSize0 = height / 3
      line[1].CurveSize1 = height / 3
      line[1].Width0 = line[2] * pixel * (1 - forward / depth)
      line[1].Width1 = line[2] * pixel * (taper - forward / depth)
      line[1].ZOffset = forward
    end
    plate[1].Size = Vector3.new(0.03, plate[2] * pixel, plate[2] * pixel)
    local toward = camera.CFrame.Position - frame.Position
    for index, ring in { halo, dot } do
      local facing = math.max(toward.Unit:Dot(frame.XVector), 0.25)
      local lift = math.min(math.max(13 + index, 9 / facing + index) * pixel, toward.Magnitude / 2)
      local size = ring[2] * pixel * (1 - lift / toward.Magnitude)
      ring[1].Size = Vector3.new(0.03, size, size)
      ring[1].CFrame = CFrame.lookAt(frame.Position + toward.Unit * lift, camera.CFrame.Position)
        * CFrame.Angles(0, math.pi / 2, 0)
    end
    local point = camera:WorldToViewportPoint(frame.Position)
    local seen = point.Z > 0 and string.format("%.0f %.0f", point.X, point.Y)
      or string.format("%.0f %.0f", point.X < view.X / 2 and view.X or 0, view.Y)
    if seen ~= said then
      said = seen
      print("CITY_SPOT " .. id .. " " .. seen)
    end
  end)
end)
