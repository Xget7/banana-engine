-- Preserve the decoded tree. Only move roots out of InsertService's wrapper.
local player = game.Players:GetPlayers()[1]
local command = Instance.new("BindableEvent")
command.Name = "CityModels"
command.Parent = game:GetService("ServerStorage")
local imports = {}
local function remove(roots)
  for _, obj in roots do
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
command.Event:Connect(function(op, id, active, original, unit)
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
