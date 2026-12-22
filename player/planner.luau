local http = game:GetService("HttpService")
local commands = Instance.new("BindableEvent")
commands.Name = "CityPlanner"
commands.Parent = game:GetService("ServerStorage")
local white = Color3.fromRGB(255, 255, 255)
local pins = {}
local function send(data)
  print("CITY_PLAN " .. http:JSONEncode(data))
end
local function glow(parent, name, size, frame)
  local part = Instance.new("Part")
  part.Name = name
  part.Anchored = true
  part.CanCollide = false
  part.CanQuery = false
  part.CanTouch = false
  part.Color = white
  part.Size = size
  part.Material = Enum.Material.Neon
  part.CFrame = frame
  part.Parent = parent
  return part
end
local function surfaceAt(point)
  local hit = workspace:Raycast(point + Vector3.new(0, 0.5, 0), Vector3.new(0, -1, 0))
  if hit and hit.Normal.Y >= 0.85 then
    return hit
  end
end
local function clearPins()
  for _, pin in pins do
    pin.marker:Destroy()
  end
  table.clear(pins)
  send({ pins = 0 })
end
local function pinSite(value)
  local x, y, z = value:match("^([%d%.%-]+) ([%d%.%-]+) ([%d%.%-]+)$")
  x, y, z = tonumber(x), tonumber(y), tonumber(z)
  if not x or not y or not z or math.max(math.abs(x), math.abs(y), math.abs(z)) > 1000000 then
    return send({ error = "Invalid point." })
  end
  local selected = Vector3.new(x, y, z)
  local hit = surfaceAt(selected)
  if not hit or (hit.Position - selected).Magnitude >= 0.05 then
    return send({ error = "Pick a flat surface." })
  end
  local point = hit.Position
  if #pins >= 2 then
    return send({ error = "Two points selected. Clear them to start over." })
  end
  for _, pin in pins do
    if (pin.point - point).Magnitude < 8 then
      return send({ error = "Leave 8 studs between points." })
    end
  end
  local n = #pins + 1
  local marker = Instance.new("Model")
  marker.Name = "BuildPoint" .. n
  marker.Parent = workspace
  local disk = CFrame.fromMatrix(point, hit.Normal, Vector3.zAxis:Cross(hit.Normal).Unit)
  local foot = glow(marker, "Target", Vector3.new(0.03, 0.78, 0.78), disk * CFrame.new(0.025, 0, 0))
  foot.Shape = Enum.PartType.Cylinder
  local post =
    glow(marker, "Pin", Vector3.new(0.07, 1.45, 0.07), CFrame.new(point) * CFrame.new(0, 0.75, 0))
  local gui = Instance.new("BillboardGui")
  gui.Size = UDim2.fromOffset(23, 23)
  gui.StudsOffsetWorldSpace = Vector3.new(0, 0.8, 0)
  gui.AlwaysOnTop = true
  local number = Instance.new("TextLabel")
  number.Size = UDim2.fromScale(1, 1)
  number.Text = tostring(n)
  number.Font = Enum.Font.BuilderSansBold
  number.TextSize = 13
  number.TextColor3 = white
  number.BackgroundColor3 = Color3.fromRGB(37, 38, 42)
  number.BorderSizePixel = 0
  local circle = Instance.new("UICorner")
  circle.CornerRadius = UDim.new(0.5, 0)
  circle.Parent = number
  number.Parent = gui
  gui.Parent = post
  pins[n] = { point = point, marker = marker }
  send({ pins = n })
end
commands.Event:Connect(function(op, value)
  if op == "pin" then
    pinSite(value)
  elseif op == "clearPins" then
    clearPins()
  end
end)
send({ ready = true })
