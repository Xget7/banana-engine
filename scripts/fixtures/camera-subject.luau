local storage = game:GetService("ReplicatedStorage")
local name = "CameraSubjectProbe"
if game:GetService("RunService"):IsServer() then
  local folder = Instance.new("Folder")
  folder.Name = name
  local old = Instance.new("Humanoid")
  old.Name = "Old"
  old.Parent = folder
  local new = Instance.new("Humanoid")
  new.Name = "New"
  new.Parent = folder
  local remote = Instance.new("RemoteEvent")
  local removed, finished = false, false
  remote.OnServerEvent:Connect(function(_, command)
    if command == "remove" then
      old:Destroy()
      removed = true
    elseif command == "finish" then
      finished = true
    end
  end)
  remote.Parent = folder
  folder.Parent = storage
  local deadline = os.clock() + 1.5
  repeat
    task.wait()
  until finished or os.clock() > deadline
  folder:Destroy()
  assert(removed and finished, "client did not finish the subject change")
  return true
end

local folder = storage:WaitForChild(name, 1)
local remote = folder:WaitForChild("RemoteEvent", 1)
local old = folder:WaitForChild("Old", 1)
local new = folder:WaitForChild("New", 1)
assert(old and new)
local camera = Instance.new("Camera")
camera.Parent = workspace
camera.CameraSubject = old
task.wait()
local changes = {}
camera:GetPropertyChangedSignal("CameraSubject"):Connect(function()
  table.insert(changes, camera.CameraSubject or false)
end)
remote:FireServer("remove")
local deadline = os.clock() + 0.5
repeat
  task.wait()
until not folder:FindFirstChild("Old") or os.clock() > deadline
task.wait(0.15)
assert(not folder:FindFirstChild("Old"), "server removal did not replicate")
assert(camera.CameraSubject == old and #changes == 0, "removal cleared the camera subject")
camera.CameraSubject = new
task.wait(0.1)
assert(camera.CameraSubject == new and #changes == 1 and changes[1] == new)
camera.CameraSubject = nil
task.wait()
assert(camera.CameraSubject == new and #changes == 1, "nil cleared the camera subject")
camera:Destroy()
remote:FireServer("finish")
return true
