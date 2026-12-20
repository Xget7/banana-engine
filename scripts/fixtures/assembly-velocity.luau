local root = Instance.new("Part")
local arm = Instance.new("Part")
local function part(p, x)
  p.Size = Vector3.new(2, 2, 2)
  p.CFrame = CFrame.new(x, 10, 0)
  p.Parent = workspace
end
local ok, err = pcall(function()
  part(root, 10)
  part(arm, 14)
  local weld = Instance.new("WeldConstraint")
  weld.Part0 = root
  weld.Part1 = arm
  weld.Parent = root

  local center = Vector3.new(12, 10, 0)
  local function close(actual, expected)
    assert((actual - expected).Magnitude < 1e-4, tostring(actual))
  end
  local linear = Vector3.new(1, 2, 3)
  root.AssemblyLinearVelocity = linear
  close(arm:GetVelocityAtPosition(Vector3.zero), linear)
  root.AssemblyAngularVelocity = Vector3.new(0, 2, 0)
  close(arm.AssemblyCenterOfMass, center)
  close(root:GetVelocityAtPosition(center), linear)
  close(root:GetVelocityAtPosition(arm.Position), Vector3.new(1, 2, -1))
  close(arm:GetVelocityAtPosition(root.Position), Vector3.new(1, 2, 7))
  close(arm:GetVelocityAtPosition(center + Vector3.new(0, 0, 3)), Vector3.new(7, 2, 3))
  root.Anchored = true
  close(arm.AssemblyCenterOfMass, center)
  root.AssemblyLinearVelocity = linear
  root.AssemblyAngularVelocity = Vector3.new(0, 2, 0)
  close(arm:GetVelocityAtPosition(arm.Position), Vector3.new(1, 2, -1))
  assert(not pcall(function()
    root:GetVelocityAtPosition("bad")
  end))
end)
arm:Destroy()
root:Destroy()
assert(ok, err)
return true
