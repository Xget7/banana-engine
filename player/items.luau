-- Server-owned tools for this local single-player session.
local player = game.Players:GetPlayers()[1]
local commands = Instance.new("BindableEvent")
commands.Name = "CityItems"
commands.Parent = game:GetService("ServerStorage")
local catalog, slots, owned = {}, {}, {}
local function tell(message)
  print("CITY_ITEM " .. message)
end
local function living()
  local c = player.Character
  local h = c and c:FindFirstChildOfClass("Humanoid")
  return h and h.Health > 0 and not h.Sit and h
end
local marker, pickup
local function make(slot)
  local entry = catalog[slot]
  local tool = Instance.new("Tool")
  tool.Name = entry.name
  tool.CanBeDropped = false
  local handle = entry.handle:Clone()
  handle.Name = "Handle"
  handle.Anchored = false
  handle.CanCollide = false
  handle.Massless = true
  handle.Parent = tool
  local light = Instance.new("PointLight")
  light.Color = entry.color
  light.Range = 24
  light.Brightness = 3
  light.Enabled = false
  light.Parent = handle
  local material = handle.Material
  local generation = 0
  local function glow(on)
    generation += 1
    local cycle = generation
    if on and entry.at then
      task.spawn(function()
        while cycle == generation and tool.Parent == player.Character do
          light.Brightness = 5
          task.wait(0.4)
          if cycle ~= generation then
            break
          end
          light.Brightness = 0.6
          task.wait(0.4)
        end
      end)
    end
    light.Enabled = on
    handle.Material = on and Enum.Material.Neon or material
  end
  local function acquired()
    if not owned[slot] then
      owned[slot] = true
      tell("slot " .. slot .. " " .. entry.name)
    end
  end
  tool.Equipped:Connect(function()
    handle.CanCollide = false
    acquired()
    tell("held " .. slot)
  end)
  tool.Unequipped:Connect(function()
    glow(false)
    if slots[slot] == tool then
      tell("clear " .. slot)
    end
  end)
  tool.Activated:Connect(function()
    if tool.Parent ~= player.Character or not living() then
      return
    end
    glow(not light.Enabled)
    tell("note " .. entry.name .. (light.Enabled and " on" or " off"))
  end)
  slots[slot] = tool
  if entry.at and not owned[slot] then
    -- Simulated players can auto-equip any loose Tool they touch. Keep the
    -- actual Tool off the map until the local player claims the pickup.
    tool.Parent = game:GetService("ServerStorage")
    marker = handle:Clone()
    marker.Name = "BeaconPickup"
    marker.Anchored = true
    marker.CFrame = CFrame.new(entry.at)
    marker.Touched:Connect(function(part)
      if player.Character and part:IsDescendantOf(player.Character) then
        pickup()
      end
    end)
    marker.Parent = workspace
  else
    acquired()
    tool.Parent = player:WaitForChild("Backpack")
  end
end
local function lamp(name, color, at)
  local h = Instance.new("Part")
  h.Size = Vector3.new(0.7, 1.45, 0.7)
  h.Color = color
  h.Shape = Enum.PartType.Cylinder
  catalog[#catalog + 1] = { name = name, handle = h, color = color, at = at }
  make(#catalog)
end
lamp("Lantern", Color3.fromRGB(255, 198, 73))
local pad = workspace:FindFirstChild("ClearviewSpawn")
if pad then
  lamp("Beacon", Color3.fromRGB(65, 229, 246), pad.Position + Vector3.new(0, 2, -7))
end
local function equip(slot)
  local h = living()
  local tool = slots[slot]
  if not h or not tool or (catalog[slot] and not owned[slot]) then
    return
  end
  if tool.Parent == player.Character then
    h:UnequipTools()
  elseif tool.Parent == player.Backpack then
    h:EquipTool(tool)
  end
end
pickup = function()
  local h = living()
  local tool = slots[2]
  if not h or not tool or not marker or owned[2] then
    return
  end
  if (player.Character.HumanoidRootPart.Position - marker.Position).Magnitude > 13 then
    tell("note Move closer to the blue beacon")
    return
  end
  marker:Destroy()
  marker = nil
  tool.Parent = player.Backpack
  h:EquipTool(tool)
end
local loading, imported = false, {}
local function load(id)
  if imported[id] then
    tell("note Already in your backpack")
    return
  end
  if loading or #catalog >= 9 or slots[#catalog + 1] then
    tell("note Busy or hotbar full")
    return
  end
  loading = true
  tell("note Loading item")
  local model
  local ok = pcall(function()
    model = game:GetService("InsertService"):LoadAsset(id)
    local source = model:FindFirstChildWhichIsA("Tool", true)
      or model:FindFirstChildWhichIsA("Accessory", true)
    local h = source and source:FindFirstChild("Handle")
    if not h or not (h.ClassName == "Part" or h.ClassName == "MeshPart") then
      return
    end
    -- Keep only the handle and plain visual children. The loaded model stays unparented.
    for _, child in h:GetChildren() do
      if child:IsA("SpecialMesh") or child:IsA("Decal") or child:IsA("SurfaceAppearance") then
        child:ClearAllChildren()
      else
        child:Destroy()
      end
    end
    local size = h.Size
    if math.max(size.X, size.Y, size.Z) > 12 then
      return
    end
    local name = source.Name:gsub("%c", " "):sub(1, 32)
    local slot = #catalog + 1
    catalog[slot] = { name = name, handle = h:Clone(), color = Color3.fromRGB(255, 241, 199) }
    make(slot)
    imported[id] = slot
    tell("note Added " .. name)
  end)
  if model then
    model:Destroy()
  end
  loading = false
  if not ok then
    tell("note Asset unavailable or restricted")
  elseif not imported[id] then
    tell("note Needs a Tool or Accessory with a small Handle")
  end
end
commands.Event:Connect(function(op, value)
  if op == "slot" then
    equip(value)
  elseif op == "pickup" then
    pickup()
  elseif op == "load" then
    task.spawn(load, value)
  end
end)
local function monitor(character)
  local h = character:WaitForChild("Humanoid")
  local function visibility()
    tell((h.Sit or h.Health <= 0) and "hide" or "show")
  end
  h:GetPropertyChangedSignal("Sit"):Connect(visibility)
  h.Died:Connect(visibility)
  visibility()
end
player.CharacterAdded:Connect(function(character)
  tell("held 0")
  for slot in owned do
    local old = slots[slot]
    if old and old.Parent then
      old:Destroy()
    end
    make(slot)
  end
  monitor(character)
end)
if player.Character then
  task.spawn(monitor, player.Character)
end

-- Track native Tools independently of the light templates. Preserve the
-- actual instance, scripts, constraints, grip and activation behavior.
local function attachPack(pack)
  local function register(tool)
    if not tool:IsA("Tool") then
      return
    end
    for _, existing in slots do
      if existing == tool then
        return
      end
    end
    local slot = 9
    while slot > #catalog and slots[slot] do
      slot -= 1
    end
    if slot <= #catalog then
      tell("note Hotbar full")
      return
    end
    slots[slot] = tool
    tell("slot " .. slot .. " " .. tool.Name:gsub("%c", " "):sub(1, 32))
    tool.Equipped:Connect(function()
      tell("held " .. slot)
    end)
    tool.Unequipped:Connect(function()
      tell("clear " .. slot)
    end)
    tool.AncestryChanged:Connect(function()
      if slots[slot] == tool and tool.Parent ~= player.Character and tool.Parent ~= pack then
        slots[slot] = nil
        tell("remove " .. slot)
      end
    end)
  end
  pack.ChildAdded:Connect(register)
  for _, tool in pack:GetChildren() do
    register(tool)
  end
end
player.ChildAdded:Connect(function(child)
  if child:IsA("Backpack") then
    attachPack(child)
  end
end)
attachPack(player:WaitForChild("Backpack"))
