local center = Vector3.new(128, 1900, -112)
local size = Vector3.new(2, 2, 2)
local function block(name, y)
  local part = Instance.new("Part")
  part.Name = name
  part.Anchored = true
  part.Size = size
  part.Position = center + Vector3.yAxis * y
  return part
end

local top = block("Top", 1)
local base = block("Base", -1)
local params = RaycastParams.new()
params.IncludeInstances = { base, top }
local from = CFrame.new(center + Vector3.xAxis * 8)
for _, first in { base, top } do
  local second = if first == base then top else base
  first.Parent = workspace
  second.Parent = workspace
  for _, growth in { 0, 0.25 } do
    params.SizeGradient = growth
    for i, direction in { Vector3.new(-16, 0, 0), -16 * Vector3.xAxis } do
      local hit = workspace:Blockcast(from, size, direction, params)
      local at = hit.Position - center
      log("BE-608", first.Name, growth, i, hit.Instance.Name, string.format("%.3f,%.3f,%.3f", at.X, at.Y, at.Z))
    end
  end
  first.Parent = nil
end
base:Destroy()
top:Destroy()
log("done")
