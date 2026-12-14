local function cityCamera()
  local c = workspace.CurrentCamera
  c.CameraType = Enum.CameraType.Scriptable
  c.CFrame = CFrame.lookAt(Vector3.new(320, 840, 3260), Vector3.new(320, 410, 2500))
end
cityCamera()
game:GetService("RunService").RenderStepped:Connect(cityCamera)
