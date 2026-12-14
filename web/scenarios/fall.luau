-- Drops the player out of the world and reports the character that replaces it, and whether it can walk.
local player = game:GetService("Players").LocalPlayer
local first = player.Character
player.CharacterAdded:Connect(function(character)
  local root = character:WaitForChild("HumanoidRootPart")
  local from = root.Position
  print("FALL respawned", character ~= first, from)
  local walked
  walked = game:GetService("RunService").Heartbeat:Connect(function()
    local moved = (root.Position - from) * Vector3.new(1, 0, 1)
    if moved.Magnitude > 10 then
      walked:Disconnect()
      print("FALL walked", root.Position)
    end
  end)
end)
first.HumanoidRootPart.CFrame = CFrame.new(0, workspace.FallenPartsDestroyHeight + 5, 0)
print("FALL dropped", workspace.FallenPartsDestroyHeight, game:GetService("Players").RespawnTime)
