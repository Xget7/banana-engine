local crew = workspace:WaitForChild("CityRobots")
local last
repeat
  task.wait()
  last = crew:GetChildren()[#roles]
until last and last:GetAttribute("Pose")
local site = crew:GetAttribute("Site")
local camera = workspace.CurrentCamera
camera.CameraType = Enum.CameraType.Scriptable
camera.FieldOfView = 40
camera.CFrame = CFrame.lookAt(site * Vector3.new(0, 44, -62), site * Vector3.new(0, 0, 2))
for _, role in roles do
  assert(crew:FindFirstChild(role), role)
end
if ending == "close" then
  local lead = crew:FindFirstChild(roles[1]).HumanoidRootPart
  camera.FieldOfView = 50
  game:GetService("RunService").RenderStepped:Connect(function()
    camera.CFrame =
      CFrame.lookAt(lead.Position + Vector3.new(9, 6, 9), lead.Position + Vector3.new(0, 0.5, 0))
  end)
end
print("STAGE READY", #roles)
