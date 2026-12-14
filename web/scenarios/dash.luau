-- Seats the player in the place's first car and reports the interface the car hands its driver.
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
  print("DASH no car")
  return
end
local gui = player:WaitForChild("PlayerGui")
local before = {}
for _, c in gui:GetChildren() do
  before[c] = true
end
humanoid.Seated:Once(function()
  task.wait(2)
  for _, screen in gui:GetChildren() do
    if not before[screen] then
      local shown, all, buttons = 0, 0, 0
      for _, d in screen:GetDescendants() do
        if d:IsA("GuiObject") then
          all += 1
          local size = d.AbsoluteSize
          if d.Visible and size.X > 0 and size.Y > 0 then
            shown += 1
          end
          if d:IsA("GuiButton") then
            buttons += 1
            print(
              "DASH button",
              d:GetFullName(),
              d.Visible,
              d.AbsolutePosition,
              d.AbsoluteSize,
              d:IsA("TextButton") and d.Text or ""
            )
          end
        end
      end
      print(
        "DASH screen",
        screen.Name,
        screen.ClassName,
        screen:IsA("ScreenGui") and screen.Enabled,
        "objects",
        all,
        "shown",
        shown,
        "buttons",
        buttons
      )
      for _, c in screen:GetChildren() do
        print(
          "DASH child",
          c.ClassName,
          c.Name,
          c:IsA("GuiObject") and c.Visible,
          c:IsA("GuiObject") and c.AbsoluteSize,
          c:IsA("LuaSourceContainer") and c.Enabled
        )
      end
    end
  end
  print("DASH done")
end)
root.CFrame = seat.CFrame + Vector3.new(0, 4, 0)
