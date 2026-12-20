-- Compare pair checks with a filtered ray in an isolated nested world.
local outer = Instance.new("WorldModel")
local inner = Instance.new("WorldModel", outer)
local a = Instance.new("Part", inner)
local b = Instance.new("Part", inner)
a.Anchored, b.Anchored = true, true
a.Position, b.Position = Vector3.zero, Vector3.new(12, 0, 0)
local function sample(label)
    local ok, result = pcall(function() return a:CanCollideWith(b) end)
    local hit = inner:Raycast(Vector3.new(0, 10, 0), Vector3.new(0, -20, 0))
    log(label, ok, if ok then result else "error", hit ~= nil and hit.Instance == a)
end
local success, problem = pcall(function()
    sample("detached")
    outer.Parent = workspace
    inner:RegisterCollisionGroup("RookPairFixture")
    a.CollisionGroup = "RookPairFixture"
    sample("enabled")
    inner:CollisionGroupSetCollidable("RookPairFixture", "Default", false)
    sample("blocked")
    inner.UseWorkspaceCollisionGroups = true
    sample("workspace groups")
    inner.UseWorkspaceCollisionGroups = false
    sample("restored")
    b.Parent = outer
    sample("different roots")
    b.Parent = inner
    outer.Parent = game:GetService("ReplicatedStorage")
    sample("outside workspace")
end)
outer:Destroy()
if not success then error(problem) end
