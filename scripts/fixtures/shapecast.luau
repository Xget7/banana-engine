local function check(world)
  local start = CFrame.new(0, 10, 0)
  local down = Vector3.new(0, -12, 0)
  local target = Instance.new("Part")
  target.Anchored = true
  target.Size = Vector3.new(4, 2, 4)
  target.CFrame = CFrame.new(0, 0, 0)
  target.Parent = world
  local source = Instance.new("Part")
  source.Anchored = true
  source.Size = Vector3.new(2, 2, 2)
  source.CFrame = start
  source.Parent = world
  local params = RaycastParams.new()
  params.IncludeInstances = { source, target }
  local function hit(result, distance)
    assert(result and result.Instance == target, "expected target")
    assert(math.abs(result.Distance - distance) < 0.002, tostring(result.Distance))
    assert(math.abs(result.Position.Y - 1) < 0.002, tostring(result.Position))
    assert((result.Normal - Vector3.yAxis).Magnitude < 0.002, tostring(result.Normal))
  end
  hit(world:Shapecast(source, down, params), 8)
  -- The source itself lies in this sweep. An override never moves it.
  hit(world:Shapecast(source, down, params, CFrame.new(0, 13, 0), Vector3.new(2, 4, 2)), 10)
  assert(source.CFrame == start and source.Size.Y == 2)
  assert(world:Shapecast(source, down, params, CFrame.new()) == nil)
  params.ExcludeInstances = { target }
  assert(world:Shapecast(source, down, params) == nil)
  params.ExcludeInstances = nil
  params.IncludeInstances = { target }
  assert(params.Margin == 0 and params.SizeGradient == 0)
  local empty = Instance.new("MeshPart")
  empty.CFrame = start
  hit(world:Shapecast(empty, down, params), 9 - empty.Size.Y / 2)
  empty:Destroy()
  local detached = Instance.new("Part")
  detached.Size = source.Size
  detached.CFrame = start * CFrame.Angles(0, 0, math.pi / 4)
  hit(world:Shapecast(detached, down, params), 9 - math.sqrt(2))
  detached:Destroy()
  params.Margin = 0.5
  hit(world:Raycast(start.Position, down, params), 8.5)
  hit(world:Blockcast(start, source.Size, down, params), 7.5)
  hit(world:Spherecast(start.Position, 1, down, params), 7.5)
  params.SizeGradient = 0.5
  hit(world:Shapecast(source, down, params), 7.5 / (1 + 0.5 / 12))
  hit(world:Spherecast(start.Position, 1, down, params), 7.5 / (1 + 0.75 / 12))
  params.Margin = 0
  params.SizeGradient = -0.5
  hit(world:Blockcast(start, source.Size, down, params), 8 / (1 - 0.5 / 12))
  params.SizeGradient = 0
  source.Shape = Enum.PartType.Ball
  assert(world:Shapecast(source, down, params, CFrame.new(2.9, 10, 2.9)) == nil)
  hit(world:Blockcast(CFrame.new(2.9, 10, 2.9), source.Size, down, params), 8)
  world:Shapecast(source, Vector3.new(0 / 0, 0, 0))
  for _, bad in
    {
      function()
        params.Margin = -1
      end,
      function()
        params.SizeGradient = -2
      end,
      function()
        params.Margin = math.huge
      end,
      function()
        params.SizeGradient = 0 / 0
      end,
      function()
        world:Shapecast(source, down * 100)
      end,
      function()
        world:Shapecast(source, down, nil, nil, Vector3.new(-1, 1, 1))
      end,
      function()
        world:Shapecast(nil, down)
      end,
      function()
        world:Shapecast(workspace.Terrain, down)
      end,
      function()
        params.Margin = 1
        world:Spherecast(start.Position, 256, down, params)
      end,
    }
  do
    assert(not pcall(bad))
  end
  source:Destroy()
  target:Destroy()
end

check(workspace)
local model = Instance.new("WorldModel")
model.Parent = workspace
check(model)
model:Destroy()
return true
