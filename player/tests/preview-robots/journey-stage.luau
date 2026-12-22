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
local deep = (#roles - 1) * 9
camera.CFrame = CFrame.lookAt(
  site * Vector3.new(0, 15 + deep * 0.5, -36 - deep * 0.35),
  site * Vector3.new(0, 1.5, deep * 0.4)
)
for _, role in roles do
  assert(crew:FindFirstChild(role), role)
end
print("STAGE READY", #roles)
