local outer = Instance.new("WorldModel", workspace)
local model = Instance.new("WorldModel", outer)
local a = Instance.new("Part", model)
local b = Instance.new("Part", model)
a.Anchored = true
b.Anchored = true
assert(a:CanCollideWith(b))
b.Parent = outer
assert(not pcall(function()
  return a:CanCollideWith(b)
end))
b.Parent = model
local group = "PairProbe"
local success = pcall(function()
  model:RegisterCollisionGroup(group)
end)
if game:GetService("RunService"):IsServer() then
  assert(success and model:IsCollisionGroupRegistered(group))
  assert(not workspace:IsCollisionGroupRegistered(group))
  a.CollisionGroup = group
  model:CollisionGroupSetCollidable(group, "Default", false)
  assert(not a:CanCollideWith(b) and not b:CanCollideWith(a))
  model.UseWorkspaceCollisionGroups = true
  assert(a:CanCollideWith(b))
  model.UseWorkspaceCollisionGroups = false
  assert(not a:CanCollideWith(b))
  model:UnregisterCollisionGroup(group)
  assert(a:CanCollideWith(b))
else
  assert(not success and not model:IsCollisionGroupRegistered(group))
end
outer:Destroy()
return true
