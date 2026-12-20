-- Transient geometry in a blank playtest. Log each path before changing the scene.
local service = game:GetService("PathfindingService")
local scene = Instance.new("Model")
local origin = Vector3.new(0, 512, 0)
local start = origin - Vector3.xAxis * 15
local goal = origin + Vector3.xAxis * 15
local paths = {}
local function box(x, y, z, width, height, depth)
  local p = Instance.new("Part")
  p.Anchored = true
  p.Size = Vector3.new(width, height, depth)
  p.Position = origin + Vector3.new(x, y, z)
  p.Parent = scene
  return p
end
local function route(label, radius, height, jump, costs)
  task.wait(0.5)
  local path = service:CreatePath({
    AgentRadius = radius,
    AgentHeight = height,
    AgentCanJump = jump,
    WaypointSpacing = 4,
    Costs = costs or {},
  })
  table.insert(paths, path)
  local resumed = false
  task.defer(function()
    resumed = true
  end)
  path:ComputeAsync(start, goal)
  local points = path:GetWaypoints()
  log(label, path.Status.Name, resumed, #points)
  for i, point in points do
    local v = point.Position - origin
    log(i, string.format("%.2f %.2f %.2f", v.X, v.Y, v.Z), point.Action.Name, point.Label)
  end
  return path
end
local ok, problem = pcall(function()
  box(0, -1, 0, 64, 2, 64)
  scene.Parent = workspace
  local open = route("open", 2, 5, false)
  local events = {}
  open.Blocked:Connect(function(i)
    table.insert(events, "B" .. i)
  end)
  open.Unblocked:Connect(function(i)
    table.insert(events, "U" .. i)
  end)
  local wall = box(0, 5, 0, 2, 10, 18)
  route("detour", 2, 5, false)
  wall.Position += Vector3.yAxis * 30
  task.wait(0.5)
  log("moving obstacle", table.concat(events, ","))
  wall:Destroy()
  open:Destroy()
  table.remove(paths, 1)
  local barrier = box(-15, 6, 0, 8, 12, 8)
  route("blocked start", 2, 5, false)
  barrier.Position = goal + Vector3.yAxis * 6
  route("blocked goal", 2, 5, false)
  barrier:Destroy()
  local left = box(0, 6, -18, 6, 12, 30)
  local right = box(0, 6, 18, 6, 12, 30)
  local roof = box(0, 7, 0, 6, 2, 6)
  route("narrow", 1, 5, false)
  route("wide agent", 4, 5, false)
  route("tall agent", 1, 8, false)
  left:Destroy()
  right:Destroy()
  roof:Destroy()
  local step = box(0, 2, 0, 4, 4, 64)
  route("walk only", 2, 5, false)
  route("jump allowed", 2, 5, true)
  step:Destroy()
  box(0, 0, 0, 8, 0.5, 16).Material = Enum.Material.Grass
  route("avoid grass", 2, 5, false, { Grass = math.huge })
end)
for _, path in paths do
  path:Destroy()
end
scene:Destroy()
if not ok then
  error(problem)
end
