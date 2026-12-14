-- Server side of the `insert` test: loads a model file as a game loads an asset and puts it in the running world.
local model = game:GetService("InsertService"):LoadAsset(8000000000000001)
local all = model:GetDescendants()
local scripts = 0
for _, d in all do
  if d:IsA("BaseScript") then
    scripts += 1
  end
end
-- Set down on the ground, 40 studs in front of the spawn.
local box, size = model:GetBoundingBox()
local ground = workspace:Raycast(Vector3.new(0, 50, -40), Vector3.new(0, -200, 0))
model:PivotTo(
  model:GetPivot()
    + (Vector3.new(0, (ground and ground.Position.Y or 0) + size.Y / 2 + 0.5, -40) - box.Position)
)
for _, child in model:GetChildren() do
  child.Parent = workspace
end
print("IGNITE model loaded", #all, "instances", scripts, "scripts")
