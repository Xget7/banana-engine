local block = Instance.new("Part")
block.Name = "RaycastFixture"
block.Anchored = true
block.Size = Vector3.new(2, 2, 2)
block.CFrame = CFrame.new()
block.Material = Enum.Material.Plastic
block.CanCollide = true
block.CanQuery = true
block.CollisionGroup = "Default"
block.Parent = workspace

local ok, result = pcall(function()
  local params = RaycastParams.new()
  params.IncludeInstances = { block }
  params.CollisionGroup = "Default"
  params.RespectCanCollide = false
  local origin = Vector3.new(0, 5, 0)
  local direction = Vector3.new(0, -10, 0)
  local hit = workspace:Raycast(origin, direction, params)
  local epsilon = 1e-4
  assert(hit and hit.Instance == block, "expected fixture hit")
  assert((hit.Position - Vector3.new(0, 1, 0)).Magnitude <= epsilon, tostring(hit.Position))
  assert((hit.Normal - Vector3.new(0, 1, 0)).Magnitude <= epsilon, tostring(hit.Normal))
  assert(math.abs(hit.Distance - 4) <= epsilon, tostring(hit.Distance))
  assert(hit.Material == Enum.Material.Plastic, tostring(hit.Material))
  assert(workspace:Raycast(Vector3.new(2, 5, 0), direction, params) == nil, "offset")
  assert(workspace:Raycast(origin, Vector3.new(0, -3, 0), params) == nil, "short")
  params.ExcludeInstances = { block }
  assert(workspace:Raycast(origin, direction, params) == nil, "exclude wins")
  return true
end)
block:Destroy()
assert(ok, result)
return result
