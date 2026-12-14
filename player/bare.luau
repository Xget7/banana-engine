-- Let Roblox's Backpack CoreScript own inventory display and input.
local StarterGui = game:GetService("StarterGui")
StarterGui:SetCoreGuiEnabled(Enum.CoreGuiType.All, false)
StarterGui:SetCoreGuiEnabled(Enum.CoreGuiType.Backpack, true)
-- Roblox's logo button is the top bar's too, and stays whatever a game asks. The editor shows none, so the
-- lab hides the top bar's own ScreenGui. Roblox would refuse a game's script here; Rook lets this one reach it.
task.spawn(function()
	local folder = game:GetService("CoreGui"):WaitForChild("TopBarApp", 30)
	local gui = folder and folder:WaitForChild("TopBarApp", 30)
	if gui then
		gui.Enabled = false
		print("BARE logo off")
	else
		print("BARE no top bar to hide")
	end
end)

local player = game:GetService("Players").LocalPlayer
-- The initial character exists before the server installs the city pad.
-- Subsequent characters use the engine's SpawnLocation selection directly.
local first = player.Character
local function spawnCity(character)
 local root = character:WaitForChild("HumanoidRootPart")
 local humanoid = character:WaitForChild("Humanoid")
 if character == first then
  local pad = workspace:WaitForChild("ClearviewSpawn", 3)
  if pad and player.Character == character then
   root.CFrame = pad.CFrame + Vector3.new(0,5,0)
   root.AssemblyLinearVelocity = Vector3.zero
  end
 end
 if player.Character ~= character then return end
 workspace.CurrentCamera.CameraSubject = humanoid
 print("BARE CITY_READY",root.Position)
end
player.CharacterAdded:Connect(spawnCity)
if first then task.spawn(spawnCity,first) end

-- The seat dashboard uses the same space as the hotbar.
local function backpack(character)
 local h=character:WaitForChild("Humanoid")
 local function update()
  if character == player.Character then
   StarterGui:SetCoreGuiEnabled(Enum.CoreGuiType.Backpack, h.Health>0 and not h.Sit)
  end
 end
 h:GetPropertyChangedSignal("Sit"):Connect(update)
 h.Died:Connect(update)
 update()
end
player.CharacterAdded:Connect(backpack)
if player.Character then task.spawn(backpack,player.Character) end
