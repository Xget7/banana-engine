local function check(world)
  local function cube(x)
    local p = Instance.new("Part")
    p.Size = Vector3.new(2, 2, 2)
    p.CFrame = CFrame.new(x, 20, 0)
    p.Anchored = true
    p.Parent = world
    return p
  end
  local a, b = cube(0), cube(1.9)
  assert(not world:ArePartsTouchingOthers({}))
  assert(world:ArePartsTouchingOthers({ a }))
  assert(world:ArePartsTouchingOthers({ a }, 0.099))
  assert(not world:ArePartsTouchingOthers({ a }, 0.101))
  assert(not world:ArePartsTouchingOthers({ a, b }))
  b.CanCollide = false
  assert(not world:ArePartsTouchingOthers({ a }))
  b.CanCollide = true
  b.Position = Vector3.new(2, 20, 0)
  assert(not world:ArePartsTouchingOthers({ a }))
  local ok, msg = pcall(function()
    world:ArePartsTouchingOthers({ a, Instance.new("Folder") })
  end)
  assert(not ok and string.find(msg, "BaseParts, got a Folder", 1, true))
  a:Destroy()
  b:Destroy()
end
check(workspace)
local model = Instance.new("WorldModel")
model.Parent = workspace
check(model)
model:Destroy()
return true
