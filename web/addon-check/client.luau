-- The add-on check's player side: it runs, and says which of two keys reached the game.
local UserInputService = game:GetService("UserInputService")
UserInputService.InputBegan:Connect(function(input)
  if input.KeyCode == Enum.KeyCode.J or input.KeyCode == Enum.KeyCode.K then
    print("ADDON game heard " .. input.KeyCode.Name)
  end
end)
print("ADDON client ran")
