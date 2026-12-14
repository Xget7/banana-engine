-- Seats the player in the place's first car and reports its engine being started and the car moving.
-- Nothing here starts the engine: the test clicks the button the car put on the screen.
local player = game:GetService("Players").LocalPlayer
local character = player.Character or player.CharacterAdded:Wait()
local humanoid = character:WaitForChild("Humanoid")
local root = character:WaitForChild("HumanoidRootPart")
-- The car may be put in the world after this starts, and its own scripts weld it and let it go before it can be driven.
local seat, on
for _ = 1, 100 do
  for _, d in workspace:GetDescendants() do
    if d:IsA("VehicleSeat") and d.Name == "DriveSeat" and not d.Anchored then
      seat, on = d, d:FindFirstChild("IsOn")
      break
    end
  end
  if on then
    break
  end
  task.wait(0.1)
end
if not on then
  print("IGNITE no car with a switch", seat ~= nil)
  return
end
-- A player takes a moment to reach a car, and its scripts take theirs to start (this one's waits two seconds).
task.wait(3)
on.Changed:Connect(function(value)
  print("IGNITE on", value)
end)
humanoid.Seated:Once(function()
  local from = seat.Position
  print("IGNITE sat", humanoid.SeatPart == seat, "on", on.Value)
  local moved
  moved = game:GetService("RunService").Heartbeat:Connect(function()
    if ((seat.Position - from) * Vector3.new(1, 0, 1)).Magnitude > 10 then
      moved:Disconnect()
      print("IGNITE moved", on.Value)
    end
  end)
  -- Where the car's power button is on the screen, for a failed click to be read against.
  local button = player.PlayerGui:WaitForChild("SS3", 3)
  button = button and button:FindFirstChild("Limiter", true)
  if button then
    local inset = game:GetService("GuiService"):GetGuiInset()
    print("IGNITE button at", button.AbsolutePosition + inset + button.AbsoluteSize / 2)
  end
end)
root.CFrame = seat.CFrame + Vector3.new(0, 4, 0)
