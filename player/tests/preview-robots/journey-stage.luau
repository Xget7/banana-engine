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
if ending == "handoff" or ending == "upnext" then
  camera.FieldOfView = 45
  camera.CFrame = CFrame.lookAt(
    site * Vector3.new(ending == "upnext" and -6 or 4, 9, -20),
    site * Vector3.new(ending == "upnext" and 0 or 4, 2.5, 0)
  )
end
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
if ending == "playtest" then
  local root = crew:FindFirstChild(roles[1]).HumanoidRootPart
  camera.FieldOfView = 40
  game:GetService("RunService").RenderStepped:Connect(function()
    local at = root.Position
    camera.CFrame = CFrame.lookAt((root.CFrame * CFrame.new(4, 3.5, -9)).Position, at)
  end)
end
print("STAGE READY", #roles)
