-- Counts the player's jumps and reports how high each went, against what the Humanoid's settings say it should.
local player = game:GetService("Players").LocalPlayer
local character = player.Character or player.CharacterAdded:Wait()
local humanoid = character:WaitForChild("Humanoid")
local root = character:WaitForChild("HumanoidRootPart")
local expected = humanoid.UseJumpPower and humanoid.JumpPower ^ 2 / (2 * workspace.Gravity)
  or humanoid.JumpHeight
print("TAP expects", humanoid.UseJumpPower, math.floor(expected * 100 + 0.5) / 100)
local jumps = 0
humanoid.StateChanged:Connect(function(_, state)
  if state ~= Enum.HumanoidStateType.Jumping then
    return
  end
  jumps += 1
  local n, from, top = jumps, root.Position.Y, root.Position.Y
  local rising
  rising = game:GetService("RunService").Heartbeat:Connect(function()
    top = math.max(top, root.Position.Y)
    local now = humanoid:GetState()
    if now ~= Enum.HumanoidStateType.Jumping and now ~= Enum.HumanoidStateType.Freefall then
      rising:Disconnect()
      print("TAP jumped", n, "rose", math.floor((top - from) * 100 + 0.5) / 100)
    end
  end)
end)
