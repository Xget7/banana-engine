local cube = Instance.new("Part")
cube.Anchored = false
cube.Size = Vector3.new(2, 2, 2)
cube.CFrame = CFrame.new(5, 30, 0)
cube.Parent = workspace
local function close(actual, expected)
  assert((actual - expected).Magnitude < 1e-4, tostring(actual))
end

local ok, err = pcall(function()
  local mass = cube.AssemblyMass
  local impulse = Vector3.new(mass, 0, 0)
  cube:ApplyImpulse(impulse)
  close(cube.AssemblyLinearVelocity, Vector3.zero)
  task.wait()
  local function horizontal()
    local v = cube.AssemblyLinearVelocity
    return Vector3.new(v.X, 0, v.Z)
  end
  close(horizontal(), Vector3.xAxis)
  close(cube.AssemblyAngularVelocity, Vector3.zero)
  -- The cube's inertia about Z is mass * (2^2 + 2^2) / 12.
  cube:ApplyImpulseAtPosition(impulse, cube.Position + Vector3.yAxis)
  close(horizontal(), Vector3.xAxis)
  task.wait()
  close(horizontal(), 2 * Vector3.xAxis)
  local decay = 0.95 ^ (1 / 60)
  close(cube.AssemblyAngularVelocity, -1.5 * decay * Vector3.zAxis)
  cube:ApplyAngularImpulse(mass * Vector3.zAxis)
  task.wait()
  close(cube.AssemblyAngularVelocity, 1.5 * (1 - decay) * decay * Vector3.zAxis)
  close(horizontal(), 2 * Vector3.xAxis)
  assert(not pcall(function()
    cube:ApplyImpulseAtPosition(impulse)
  end))
  cube.Anchored = true
  cube.AssemblyLinearVelocity = Vector3.zero
  cube:ApplyImpulse(impulse)
  close(cube.AssemblyLinearVelocity, Vector3.zero)
end)
cube:Destroy()
assert(ok, err)
return true
