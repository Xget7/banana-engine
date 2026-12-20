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
