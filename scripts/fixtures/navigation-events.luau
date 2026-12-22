local height = if game:GetService("RunService"):IsServer() then 100 else 200
local function box(x, offset, width, tall)
  local part = Instance.new("Part")
  part.Anchored = true
  part.Size = Vector3.new(width, tall, 16)
  part.Position = Vector3.new(x, height + offset, 0)
  part.Parent = workspace
  return part
end

local start = Vector3.new(-15, height, 0)
local goal = Vector3.new(15, height, 0)
local service = game:GetService("PathfindingService")
local foot = box(-15, -0.5, 10, 1)
local landing = box(15, -0.5, 10, 1)
local path = service:CreatePath({ AgentRadius = 1, AgentCanJump = false, WaypointSpacing = 4 })
path:ComputeAsync(start, goal)
assert(path.Status ~= Enum.PathStatus.Success and #path:GetWaypoints() == 0, "crossed a gap")
landing.Position += Vector3.new(0, 30, 0)
path:ComputeAsync(start, goal + Vector3.new(0, 30, 0))
assert(path.Status ~= Enum.PathStatus.Success and #path:GetWaypoints() == 0, "unsupported ascent")
foot:Destroy()
landing:Destroy()

local bridge = box(0, -0.5, 40, 1)
bridge.Size = Vector3.new(40, 1, 6)
local surface = CFrame.new(0, height, 0) * CFrame.Angles(0, math.pi / 4, 0)
bridge.CFrame = surface * CFrame.new(0, -0.5, 0)
path:ComputeAsync(surface.Position, surface * Vector3.new(0, 0, 10))
assert(path.Status == Enum.PathStatus.Success, "rejected a goal beside a rotated bridge")
local beside = path:GetWaypoints()
assert(
  (beside[#beside].Position - Vector3.new(2, height, 3)).Magnitude < 0.001,
  "missed the edge of a rotated bridge"
)
path:ComputeAsync(surface.Position, surface * Vector3.new(10, 0, 0))
assert(path.Status == Enum.PathStatus.Success, "rejected the centerline of a rotated bridge")
bridge:Destroy()

local floor = box(0, -0.5, 50, 1)
path:ComputeAsync(start, goal)
local steps = path:GetWaypoints()
assert(path.Status == Enum.PathStatus.Success and #steps > 2)
for i = 2, #steps do
  local delta = steps[i].Position - steps[i - 1].Position
  assert(delta.Magnitude > 0 and delta.Magnitude <= 4.001, "invalid waypoint spacing")
end
path:Destroy()

-- Force the obstacle to intersect only the segment, never an endpoint.
local direct =
  service:CreatePath({ AgentRadius = 1, AgentCanJump = false, WaypointSpacing = math.huge })
direct:ComputeAsync(start, goal)
assert(direct.Status == Enum.PathStatus.Success and #direct:GetWaypoints() == 2)
local events = {}
direct.Blocked:Connect(function(index)
  table.insert(events, index)
end)
direct.Unblocked:Connect(function(index)
  table.insert(events, -index)
end)
local wall = box(0, 4, 0.5, 8)
task.wait(0.1)
assert(#events == 0 and direct:CheckOcclusionAsync(1) == -1)
local refresh =
  service:CreatePath({ AgentRadius = 1, AgentCanJump = false, WaypointSpacing = math.huge })
refresh:ComputeAsync(start, goal)
assert(refresh.Status == Enum.PathStatus.NoPath)
local function checkRetained()
  task.wait(0.1)
  assert(#events == 0, "failed search activated obstacle events")
  assert(direct:CheckOcclusionAsync(1) == 2, "lost retained obstruction")
end
checkRetained()
wall.Position += Vector3.new(0, 12, 0)
checkRetained()
wall.Position -= Vector3.new(0, 12, 0)
checkRetained()
wall.Name = "Same obstruction"
checkRetained()
wall:Destroy()
checkRetained()
refresh:Destroy()
direct:Destroy()
floor:Destroy()
return true
