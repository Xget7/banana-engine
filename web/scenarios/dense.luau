-- On a display with two pixels to each CSS pixel (check.mjs's dense): the size the game lays its GUI out in, now and
-- each time it changes; a magenta frame 100 by 50 at (20, 20); and a button in the middle that says when it's pressed.
local camera = workspace.CurrentCamera
print("DENSE view", camera.ViewportSize)
camera:GetPropertyChangedSignal("ViewportSize"):Connect(function()
  print("DENSE view", camera.ViewportSize)
end)
local screen = Instance.new("ScreenGui")
screen.IgnoreGuiInset = true
local frame = Instance.new("Frame")
frame.Position = UDim2.fromOffset(20, 20)
frame.Size = UDim2.fromOffset(100, 50)
frame.BackgroundColor3 = Color3.fromRGB(255, 0, 255)
frame.BorderSizePixel = 0
frame.Parent = screen
local button = Instance.new("TextButton")
button.AnchorPoint = Vector2.new(0.5, 0.5)
button.Position = UDim2.fromScale(0.5, 0.5)
button.Size = UDim2.fromOffset(120, 60)
button.Text = "Press"
button.TextSize = 14
button.MouseButton1Click:Connect(function()
  print("DENSE pressed")
end)
button.Parent = screen
screen.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
