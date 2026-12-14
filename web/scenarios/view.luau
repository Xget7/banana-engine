-- Reports the size the game lays its GUI out in, now and each time it changes.
local camera = workspace.CurrentCamera
print("VIEW", camera.ViewportSize)
camera:GetPropertyChangedSignal("ViewportSize"):Connect(function()
  print("VIEW", camera.ViewportSize)
end)
