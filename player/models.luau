-- Preserve the decoded tree. Only move roots out of InsertService's wrapper.
local player = game.Players:GetPlayers()[1]
local command = Instance.new("BindableEvent")
command.Name = "CityModels"
command.Parent = game:GetService("ServerStorage")
local imports = {}
local originalBounds = {}
local function bounds(object)
  if object:IsA("Model") then
    return object:GetBoundingBox()
  elseif object:IsA("BasePart") then
    return object.CFrame, object.Size
  end
end
local function remove(roots)
  for _, obj in roots do
    originalBounds[obj] = nil
    pcall(function()
      obj:Destroy()
    end)
  end
end
local function nearPlayer(model)
  local root = player.Character and player.Character:FindFirstChild("HumanoidRootPart")
  if not root then
    error("Wait for your character to spawn")
  end
  local box, size = model:GetBoundingBox()
  local dir = root.CFrame.LookVector * Vector3.new(1, 0, 1)
  if dir.Magnitude < 0.01 then
    dir = Vector3.new(0, 0, -1)
  end
  local at = root.Position + dir.Unit * (10 + math.max(size.X, size.Z) / 2)
  local ground = workspace:Raycast(at + Vector3.new(0, 5, 0), Vector3.new(0, -120, 0))
  local center =
    Vector3.new(at.X, (ground and ground.Position.Y or at.Y - 3) + size.Y / 2 + 0.04, at.Z)
  model:PivotTo(model:GetPivot() + (center - box.Position))
end
local function vector(point)
  return { point.X, point.Y, point.Z }
end
local function placement()
  local character = player.Character
  local root = character and character:FindFirstChild("HumanoidRootPart")
  if not root then
    return {}
  end
  local params = RaycastParams.new()
  params.FilterDescendantsInstances = { character }
  params.RespectCanCollide = true
  local hit = workspace:Raycast(root.Position, Vector3.new(0, -120, 0), params)
  if not hit then
    return {}
  end
  local at = hit.Position
  local overlap = OverlapParams.new()
  overlap.FilterDescendantsInstances = { character }
  local nearby = workspace:GetPartBoundsInBox(CFrame.new(at), Vector3.new(192, 192, 192), overlap)
  local seen, boxes = {}, {}
  for _, part in nearby do
    local object = part
    while object.Parent and object.Parent ~= workspace do
      object = object.Parent
    end
    if seen[object] then
      continue
    end
    seen[object] = true
    local before = originalBounds[object]
    if not before and not object:FindFirstChildOfClass("Humanoid") then
      continue
    end
    local frame, size = bounds(object)
    if not frame or (before and before[1] == frame and before[2] == size) then
      continue
    end
    local extent = frame.RightVector:Abs() * size.X
      + frame.UpVector:Abs() * size.Y
      + frame.LookVector:Abs() * size.Z
    local distance = ((frame.Position - at):Abs() - extent * 0.5):Max(Vector3.zero).Magnitude
    if
      distance <= 96
      and math.max(extent.X, extent.Y, extent.Z) <= 4096
      and math.min(extent.X, extent.Y, extent.Z) > 0
    then
      table.insert(boxes, { distance, frame.Position, extent })
    end
  end
  table.sort(boxes, function(a, b)
    return a[1] < b[1]
  end)
  local occupied = {}
  for i = 1, math.min(#boxes, 64) do
    local box = boxes[i]
    table.insert(occupied, { position = vector(box[2]), size = vector(box[3]) })
  end
  return { player = vector(at), occupied = #occupied > 0 and occupied or nil }
end
command.Event:Connect(function(op, id, active, original, unit)
  if op == "placement" then
    print("CITY_PLACEMENT " .. id .. " " .. game:GetService("HttpService"):JSONEncode(placement()))
    return
  end
  local function report(msg)
    print("CITY_MODEL " .. string.format("%.0f", id) .. " " .. msg)
  end
  if op == "remove" then
    if imports[id] then
      remove(imports[id])
      imports[id] = nil
    end
    report("removed")
    return
  end
  if imports[id] then
    report("error Already inserted")
    return
  end
  local roots = {}
  imports[id] = roots
  local ok, reason = pcall(function()
    local model = game:GetService("InsertService"):LoadAsset(id)
    if imports[id] ~= roots then
      model:Destroy()
      return
    end
    table.insert(roots, model)
    local all = model:GetDescendants()
    if #all == 0 then
      error("Empty model")
    end
    local parts, scripts = 0, 0
    for _, obj in all do
      if obj:IsA("BaseScript") then
        scripts += 1
        if not active then
          obj.Disabled = true
        end
      end
      if obj:IsA("BasePart") then
        parts += 1
      end
    end
    local children = model:GetChildren()
    if not original and parts > 0 then
      nearPlayer(model)
    end
    for _, obj in children do
      local target = workspace
      if obj:IsA("Tool") then
        target = player.Backpack
      elseif obj:IsA("ScreenGui") then
        target = player.PlayerGui
      end
      table.insert(roots, obj)
      if unit then
        obj:SetAttribute("BananaUnit", true)
      end
      if target == workspace then
        originalBounds[obj] = unit and { bounds(obj) } or {}
      end
      obj.Parent = target
    end
    report(
      "ready "
        .. #all
        .. " instances, "
        .. parts
        .. (parts == 1 and " part, " or " parts, ")
        .. scripts
        .. (scripts == 1 and " script" or " scripts")
        .. (active and " allowed" or " blocked")
    )
  end)
  if not ok then
    remove(roots)
    imports[id] = nil
    report("error " .. tostring(reason))
  end
end)
