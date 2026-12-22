local function box(size, position)
  local part = Instance.new("Part")
  part.Anchored = true
  part.Size = size
  part.Position = position
  part.Parent = workspace
  return part
end
local floor = box(Vector3.new(80, 1, 80), Vector3.new(0, 39.5, 0))
local start = Vector3.new(-15, 40, 0)
local goal = Vector3.new(15, 40, 0)
local path = game:GetService("PathfindingService"):CreatePath({
  AgentRadius = 2,
  AgentHeight = 5,
  AgentCanJump = false,
})
local wall = box(Vector3.new(2, 8, 20), Vector3.new(0, 44, 0))
path:ComputeAsync(start, goal)
assert(path.Status == Enum.PathStatus.Success)
local waypoints = path:GetWaypoints()
assert(#waypoints >= 3)
assert((waypoints[1].Position - start).Magnitude < 0.01)
assert((waypoints[#waypoints].Position - goal).Magnitude < 0.01)
-- Check every segment where it crosses the wall's center plane.
for i = 2, #waypoints do
  local a = waypoints[i - 1].Position
  local b = waypoints[i].Position
  if a.X <= 0 and b.X >= 0 and b.X > a.X then
    local crossing = a:Lerp(b, -a.X / (b.X - a.X))
    assert(math.abs(crossing.Z) >= 12, "route intersects wall clearance")
  end
end
wall:Destroy()
path:ComputeAsync(start, goal)
assert(path.Status == Enum.PathStatus.Success and path:CheckOcclusionAsync(1) == -1)
local blocked, unblocked = {}, {}
path.Blocked:Connect(function(index)
  table.insert(blocked, index)
end)
path.Unblocked:Connect(function(index)
  table.insert(unblocked, index)
end)
local obstacle = box(Vector3.new(2, 8, 2), start + Vector3.new(0, 4, 0))
task.wait(0.1)
assert(#blocked == 0 and #unblocked == 0)
local refresh = game:GetService("PathfindingService"):CreatePath()
refresh:ComputeAsync(start, goal)
task.wait()
assert(path:CheckOcclusionAsync(1) == 1)
assert(#blocked == 0 and #unblocked == 0)
obstacle.Position += Vector3.new(0, 12, 0)
task.wait()
assert(table.concat(unblocked, ",") == "1,2" and #blocked == 0)
assert(path:CheckOcclusionAsync(1) == -1)
obstacle.Position -= Vector3.new(0, 12, 0)
task.wait()
assert(table.concat(blocked, ",") == "1,2")
assert(path:CheckOcclusionAsync(1) == 1)
obstacle:Destroy()
task.wait()
assert(table.concat(unblocked, ",") == "1,2,1,2")
assert(path:CheckOcclusionAsync(1) == -1)
refresh:Destroy()
path:Destroy()
floor:Destroy()
return true
