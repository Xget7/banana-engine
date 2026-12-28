local StarterGui = game:GetService("StarterGui")
local player = game:GetService("Players").LocalPlayer
-- The initial character exists before the server installs the city pad.
-- Subsequent characters use the engine's SpawnLocation selection directly.
local first = player.Character
print("CITY_PLAYER " .. player.UserId .. " " .. player.Name)
local function spawnCity(character)
  local root = character:WaitForChild("HumanoidRootPart")
  local humanoid = character:WaitForChild("Humanoid")
  if character == first then
    local pad = workspace:WaitForChild("ClearviewSpawn", 3)
    if pad and player.Character == character then
      root.CFrame = pad.CFrame + Vector3.new(0, 5, 0)
      root.AssemblyLinearVelocity = Vector3.zero
    end
  end
  if player.Character ~= character then
    return
  end
  workspace.CurrentCamera.CameraSubject = humanoid
  print("BARE CITY_READY", root.Position)
end
player.CharacterAdded:Connect(spawnCity)
if first then
  task.spawn(spawnCity, first)
end

-- The seat dashboard uses the same space as the hotbar.
local function backpack(character)
  local h = character:WaitForChild("Humanoid")
  local function update()
    if character == player.Character then
      StarterGui:SetCoreGuiEnabled(Enum.CoreGuiType.Backpack, h.Health > 0 and not h.Sit)
    end
  end
  h:GetPropertyChangedSignal("Sit"):Connect(update)
  h.Died:Connect(update)
  update()
end
player.CharacterAdded:Connect(backpack)
if player.Character then
  task.spawn(backpack, player.Character)
end

task.spawn(function()
  local gui = game:GetService("CoreGui"):WaitForChild("RobloxGui", 30)
  local pack = gui and gui:WaitForChild("Backpack", 30)
  local bar = pack and pack:WaitForChild("Hotbar", 30)
  if not bar then
    return
  end
  local dock = Instance.new("BindableEvent")
  dock.Name = "CityHotbar"
  dock.Parent = game:GetService("ReplicatedStorage")
  local shift = 0
  dock.Event:Connect(function(offset)
    bar.Position = bar.Position + UDim2.fromOffset(offset - shift, 0)
    shift = offset
  end)
  local previous
  local function publish()
    local slots = {}
    if pack.Parent and pack.Visible and bar.Visible then
      for _, slot in bar:GetChildren() do
        if slot:IsA("TextButton") and slot.Visible then
          local pos = slot.AbsolutePosition - bar.AbsolutePosition
          local size = slot.AbsoluteSize
          table.insert(slots, string.format("%d,%d,%d,%d", pos.X, pos.Y, size.X, size.Y))
        end
      end
    end
    local bounds = string.format("%d,%d ", bar.AbsoluteSize.X, bar.AbsoluteSize.Y)
      .. table.concat(slots, " ")
    if bounds ~= previous then
      previous = bounds
      print("CITY_HOTBAR " .. bounds)
    end
  end
  local function watch(slot)
    if slot:IsA("TextButton") then
      for _, property in { "Visible", "Position", "Size" } do
        slot:GetPropertyChangedSignal(property):Connect(publish)
      end
      publish()
    end
  end
  bar.ChildAdded:Connect(watch)
  bar.ChildRemoved:Connect(publish)
  bar:GetPropertyChangedSignal("Visible"):Connect(publish)
  bar:GetPropertyChangedSignal("Size"):Connect(publish)
  pack:GetPropertyChangedSignal("Visible"):Connect(publish)
  pack.AncestryChanged:Connect(publish)
  for _, slot in bar:GetChildren() do
    watch(slot)
  end
end)

task.spawn(function()
  local gui = game:GetService("CoreGui"):WaitForChild("RobloxGui", 30)
  local clip = gui and gui:WaitForChild("SettingsClippingShield", 30)
  local menu = clip and clip:WaitForChild("SettingsShield", 30)
  if not menu then
    return
  end
  local reset = game:GetService("ReplicatedStorage"):WaitForChild("CityRespawn")
  local function changed()
    print(menu.Visible and "CITY_MENU open" or "CITY_MENU closed")
  end
  menu:GetPropertyChangedSignal("Visible"):Connect(changed)
  changed()
  local function confirmReset(character)
    if not character or character ~= player.Character then
      return
    end
    local humanoid = character:FindFirstChildOfClass("Humanoid")
    if humanoid and humanoid.Health <= 0 then
      reset:FireServer(character)
    end
  end
  menu.DescendantAdded:Connect(function(button)
    if button.Name == "ResetCharacterButton" and button:IsA("GuiButton") then
      button.Activated:Connect(function()
        task.defer(confirmReset, player.Character)
      end)
    end
  end)
end)
