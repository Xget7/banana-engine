-- A finger on the page's canvas, then a pad: what the browser hands the page reaches the game (play.js `touch`).
-- Both walk the character through Roblox's own controls: the finger on the thumbstick they show, the pad with its stick.
local UserInputService = game:GetService("UserInputService")
local player = game:GetService("Players").LocalPlayer
local character = player.Character or player.CharacterAdded:Wait()
local root = character:WaitForChild("HumanoidRootPart")
local humanoid = character:WaitForChild("Humanoid")

print("TOUCH enabled " .. tostring(UserInputService.TouchEnabled))

local from
local function walked(what)
  print(`TOUCH {what} walked {(root.Position - from).Magnitude > 4}`)
end

UserInputService.TouchStarted:Connect(function(input)
  from = root.Position
  local gui = player.PlayerGui:FindFirstChild("TouchGui")
  print(`TOUCH began {input.Position.X // 1} {input.Position.Y // 1} gui {gui ~= nil}`)
end)
UserInputService.TouchEnded:Connect(function()
  walked("finger")
end)
UserInputService.GamepadConnected:Connect(function(pad)
  from = root.Position
  print(`TOUCH pad {pad.Name} preferred {UserInputService.PreferredInput.Name}`)
end)
UserInputService.InputBegan:Connect(function(input)
  if input.KeyCode == Enum.KeyCode.ButtonA then
    walked("pad")
  end
end)
humanoid.StateChanged:Connect(function(_, state)
  if state == Enum.HumanoidStateType.Jumping then
    print("TOUCH jumped")
  end
end)
UserInputService.GamepadDisconnected:Connect(function(pad)
  print("TOUCH left " .. pad.Name)
end)
