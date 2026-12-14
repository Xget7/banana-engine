-- Run on both sides. Each waits for the avatar to load the way a game's scripts do, then says what the player's
-- character wears there; the client looks at the character from the front.
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
local side = RunService:IsServer() and "server" or "client"
local player = Players.LocalPlayer or Players:GetPlayers()[1]
local character = player.Character or player.CharacterAdded:Wait()
if not player:HasAppearanceLoaded() then
  player.CharacterAppearanceLoaded:Wait()
end
local worn = {}
for _, child in character:GetChildren() do
  if child:IsA("Accessory") or child:IsA("Clothing") or child:IsA("ShirtGraphic") then
    table.insert(worn, child.ClassName .. " " .. child.Name)
  end
end
table.sort(worn)
local face = character.Head:FindFirstChildOfClass("Decal")
print(`SKIN {side} player {player.Name} {player.UserId} {character.Humanoid.RigType.Name}`)
print(`SKIN {side} wears {table.concat(worn, ", ")}`)
print(`SKIN {side} face {face and face.Texture or "none"}`)
print(`SKIN {side} loaded {player:HasAppearanceLoaded()}`)
if side == "client" then
  local root = character.HumanoidRootPart
  local camera = workspace.CurrentCamera
  camera.CameraType = Enum.CameraType.Scriptable
  camera.CFrame = CFrame.lookAt(
    root.Position + root.CFrame.LookVector * 7 + Vector3.new(0, 1.2, 0),
    root.Position + Vector3.new(0, 0.6, 0)
  )
end
