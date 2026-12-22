local player = game:GetService("Players"):GetPlayers()[1]
local eye = 12.5

local function insert()
  local model = game:GetService("InsertService"):LoadAsset(work)
  local roots = model:GetChildren()
  local box, size
  if model:FindFirstChildWhichIsA("BasePart", true) then
    box, size = model:GetBoundingBox()
  end
  for _, item in roots do
    if item:IsA("Tool") then
      item.Parent = player:WaitForChild("Backpack")
    elseif item:IsA("ScreenGui") then
      item.Parent = player:WaitForChild("PlayerGui")
    else
      item.Parent = workspace
    end
  end
  return roots, box and box.Position, size
end

local function stand(root, roots, center, size)
  local flat = Vector3.new(1, 0, 1)
  local away = (root.Position - center) * flat
  local from = away.Magnitude > 0.1 and away.Unit or Vector3.zAxis
  local wide = (size * flat).Magnitude / 2
  local best = math.max(wide + 6, size.Magnitude / 2 / math.tan(math.rad(35)) - eye)
  local seeing = RaycastParams.new()
  local hidden = { root.Parent }
  for _, item in roots do
    table.insert(hidden, item)
  end
  seeing.FilterDescendantsInstances = hidden
  local function clear(at)
    return not workspace:Raycast(at, center - at, seeing)
  end
  local below = workspace:Raycast(root.Position, Vector3.new(0, -20, 0), seeing)
  local far = away.Magnitude
  if below and far > best * 0.7 and far < best * 1.6 and clear(root.Position) then
    return root.Position
  end
  local bottom = center.Y - size.Y / 2
  local fallback
  for _, turn in { 0, 45, -45, 90, -90, 135, -135, 180 } do
    local side = CFrame.Angles(0, math.rad(turn), 0) * from
    local top = center + side * best
    local start = Vector3.new(top.X, center.Y + size.Y / 2 + 10, top.Z)
    local ground = workspace:Raycast(start, Vector3.new(0, -size.Y - 60, 0), seeing)
    if ground then
      local at = ground.Position + Vector3.new(0, 3.2, 0)
      fallback = fallback or at
      if math.abs(ground.Position.Y - bottom) < 12 and clear(at) then
        return at
      end
    end
  end
  if fallback then
    return fallback
  end
  root.Anchored = true
  return center + from * best
end

local function avatar()
  local character = player.Character
  local humanoid = character and character:FindFirstChildOfClass("Humanoid")
  local whole = humanoid and humanoid.Health > 0 and character:FindFirstChild("HumanoidRootPart")
  if not whole and game:GetService("Players").CharacterAutoLoads then
    player:LoadCharacter()
  end
  return player.Character
end

local function begin()
  local character, roots, center, size
  if work then
    character = avatar()
    roots, center, size = insert()
  end
  print("BANANA_PHOTO begin" .. (center and " aiming" or ""))
  if not center then
    return
  end
  local root = character and character:WaitForChild("HumanoidRootPart", 2)
  local at = center
  if root then
    at = stand(root, roots, center, size)
    character:PivotTo(CFrame.lookAt(at, Vector3.new(center.X, at.Y, center.Z)))
  end
  print(string.format("BANANA_PHOTO aim %.3f %.3f %.3f", center.X, center.Y, center.Z))
end

task.spawn(function()
  local ok, reason = pcall(begin)
  if not ok then
    print("BANANA_PHOTO failed " .. tostring(reason))
  end
end)
