local lighting = game:GetService("Lighting")
lighting.Ambient = Color3.fromRGB(170, 172, 186)
lighting.OutdoorAmbient = Color3.fromRGB(150, 152, 168)
lighting.Brightness = 2
lighting.ClockTime = 14
local player = game:GetService("Players").LocalPlayer
local character = player.Character or player.CharacterAdded:Wait()
character:WaitForChild("HumanoidRootPart").Anchored = true
character:PivotTo(CFrame.new(0, 4, 60))
local robots = {}
repeat
  task.wait()
  robots = workspace:FindFirstChild("CityRobots") and workspace.CityRobots:GetChildren() or {}
until #robots == count
for _, robot in robots do
  local animator = robot:WaitForChild("Humanoid"):WaitForChild("Animator")
  repeat
    task.wait()
    local track = animator:GetPlayingAnimationTracks()[1]
  until track and track.Length > 0
  assert(robot.Humanoid.RigType == Enum.HumanoidRigType.R15)
end
local camera = workspace.CurrentCamera
local live = false
camera.CameraType = Enum.CameraType.Scriptable
if portraits then
  camera.FieldOfView = 20
  local order = {
    "interviewer",
    "designer",
    "planner",
    "models",
    "map",
    "gameplay",
    "ui",
    "vfx",
    "sfx",
    "animation",
    "testing",
    "supervisor",
  }
  local wall = Instance.new("Part")
  wall.Anchored = true
  wall.Size = Vector3.new(40, 40, 0.2)
  wall.Color = Color3.fromRGB(38, 44, 62)
  wall.Material = Enum.Material.SmoothPlastic
  wall.CastShadow = false
  wall.Parent = workspace
  local step = 0
  game:GetService("RunService").PreRender:Connect(function()
    local role = order[math.min(#order, step // 16 + 1)]
    local head = workspace.CityRobots[role].Head.Position
    camera.CFrame = CFrame.lookAt(head + Vector3.new(-3.4, 1.4, -9), head + Vector3.new(0, 0.15, 0))
    wall.CFrame = camera.CFrame * CFrame.new(0, 0, -16)
    step += live and 1 or 0
  end)
else
  camera.FieldOfView = 34
  camera.CFrame = CFrame.lookAt(Vector3.new(0, 9, -34), Vector3.new(0, 4.4, 0))
end
task.wait(portraits and 8 or 0.6)
live = true
print("STAGE READY", #robots)
