local id = game.Players.LocalPlayer.UserId
local input = game:GetService("UserInputService")
assert(input.TouchEnabled == (id > 32))
assert(input.GamepadEnabled == (id > 16 and id <= 32))
local sea = workspace.Sea
assert(sea.Transparency == 0)
sea.Transparency = id / 1000
local fire = workspace.Fire
fire.OnClientEvent:Connect(function(recipient)
  assert(recipient == id and math.abs(sea.Transparency - id / 1000) < 0.00001)
  print(id)
end)
fire:FireServer((id - 1 + 32) % 64 + 1)
