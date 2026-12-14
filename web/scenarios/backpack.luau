-- A tool in the player's Backpack, equipped from Roblox's own hotbar with the 1 key, as a player of any world with
-- tools equips them (play.js `backpack`). The server gives the tool; the player's side says whether the hotbar is on
-- and what the character takes in hand.
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")

if RunService:IsServer() then
  local player = Players:GetPlayers()[1]
  local tool = Instance.new("Tool")
  tool.Name = "CheckTool"
  local handle = Instance.new("Part")
  handle.Name = "Handle"
  handle.Size = Vector3.new(1, 1, 1)
  handle.Parent = tool
  tool.Parent = player:WaitForChild("Backpack")
  print("BACKPACK server gave " .. tool.Name)
  return
end

local StarterGui = game:GetService("StarterGui")
local character = Players.LocalPlayer.Character or Players.LocalPlayer.CharacterAdded:Wait()
print(
  "BACKPACK client hotbar " .. tostring(StarterGui:GetCoreGuiEnabled(Enum.CoreGuiType.Backpack))
)
character.ChildAdded:Connect(function(child)
  if child:IsA("Tool") then
    print("BACKPACK client equipped " .. child.Name)
  end
end)
