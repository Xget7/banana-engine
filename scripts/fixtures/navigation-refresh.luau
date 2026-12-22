local height = if game:GetService("RunService"):IsServer() then 100.5 else 200.5
local function box(size, offset)
  local part = Instance.new("Part")
  part.Anchored = true
  part.Size = size
  part.Position = Vector3.new(0, height + offset, 0)
  part.Parent = workspace
  return part
end
local floor = box(Vector3.new(50, 1, 16), -0.5)
local start = Vector3.new(-15, height, 0)
local goal = Vector3.new(15, height, 0)
local service = game:GetService("PathfindingService")
local options = { AgentRadius = 1, AgentCanJump = false, WaypointSpacing = math.huge }
local path = service:CreatePath(options)
local refresh = service:CreatePath(options)
task.wait(0.1)
path:ComputeAsync(start, goal)
assert(path.Status == Enum.PathStatus.Success and #path:GetWaypoints() == 2)
local events = {}
path.Blocked:Connect(function(index)
  table.insert(events, "B" .. index)
end)
path.Unblocked:Connect(function(index)
  table.insert(events, "U" .. index)
end)
local function check(index, sequence)
  task.wait(0.1)
  assert(path:CheckOcclusionAsync(1) == index, "wrong occlusion index")
  assert(table.concat(events, ",") == sequence, "path events: " .. table.concat(events, ","))
end
local wall = box(Vector3.new(0.5, 8, 16), 4)
check(-1, "")
refresh:ComputeAsync(start, goal)
assert(refresh.Status == Enum.PathStatus.NoPath)
check(2, "")
wall.Position += Vector3.new(0, 12, 0)
check(2, "")
wall.Position -= Vector3.new(0, 12, 0)
check(2, "")
wall.Name = "Renamed"
check(2, "")
wall:Destroy()
check(2, "")
refresh:ComputeAsync(start, goal)
assert(refresh.Status == Enum.PathStatus.Success)
check(-1, "U2")
path:ComputeAsync(start, goal)
check(-1, "U2")
path:Destroy()
refresh:Destroy()
floor:Destroy()
return true
