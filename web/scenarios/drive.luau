-- Puts the player on the driver's seat of the place's first car, and reports the seating, the car moving and the leaving.
local player = game:GetService("Players").LocalPlayer
local character = player.Character or player.CharacterAdded:Wait()
local humanoid = character:WaitForChild("Humanoid")
local root = character:WaitForChild("HumanoidRootPart")
local seat
for _, d in workspace:GetDescendants() do
  if d:IsA("VehicleSeat") and d.Name == "DriveSeat" then
    seat = d
    break
  end
end
if not seat then
  print("DRIVE no car")
  return
end
print("DRIVE seat anchored", seat.Anchored)
local from
-- Seated passes the seat, as the control scripts that drive a VehicleSeat count on.
-- Only the first seating is reported: jumping out of a car can land the player on its next seat.
local seated
seated = humanoid.Seated:Connect(function(active, part)
  if not active then
    return
  end
  seated:Disconnect()
  from = seat.Position
  print(
    "DRIVE sat",
    part == seat and humanoid.SeatPart == seat,
    seat.Occupant == humanoid,
    humanoid:GetState().Name
  )
  if part ~= seat then
    print(
      "DRIVE in another seat",
      part and part:GetFullName() or "none",
      seat.Position,
      root.Position
    )
  end
  task.wait(0.5)
  -- The weld holds the root part where its frames say, which a car's own scripts may have changed.
  local weld = seat:FindFirstChild("SeatWeld")
  local off = weld and (seat.CFrame * weld.C0 * weld.C1:Inverse()).Position - root.Position
  print("DRIVE held", off ~= nil and off.Magnitude < 0.05)
  -- A car with an ignition switch starts as its own button would start it.
  local on = seat:FindFirstChild("IsOn")
  if on and on:IsA("BoolValue") and not on.Value then
    on.Value = true
  end
end)
local left
left = humanoid:GetPropertyChangedSignal("SeatPart"):Connect(function()
  if from and not humanoid.SeatPart then
    left:Disconnect()
    print("DRIVE left", seat.Occupant == nil, seat:FindFirstChild("SeatWeld") == nil)
  end
end)
local moved
moved = game:GetService("RunService").Heartbeat:Connect(function()
  if from and ((seat.Position - from) * Vector3.new(1, 0, 1)).Magnitude > 10 then
    moved:Disconnect()
    print("DRIVE moved", humanoid.SeatPart == seat)
  end
end)
print("DRIVE seat at", seat.Position, "root at", root.Position)
-- Dropped onto the seat from just above it: the touch seats.
root.CFrame = seat.CFrame + Vector3.new(0, 4, 0)
