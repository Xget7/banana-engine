local geometry = game:GetService("GeometryService")
local center = Vector3.new(160, 1900, -144)
local function text(v)
  return string.format("%.3f,%.3f,%.3f", v.X, v.Y, v.Z)
end
local function report(name, part)
  part.Anchored = true
  part.Parent = workspace
  local params = RaycastParams.new()
  params.FilterType = Enum.RaycastFilterType.Include
  params.FilterDescendantsInstances = { part }
  local down = workspace:Raycast(part.ExtentsCFrame.Position + Vector3.yAxis * 40, Vector3.yAxis * -80, params)
  local height = if down then string.format("%.3f", down.Position.Y - center.Y) else "none"
  log("BE-187", name, text(part.Size), text(part.MeshSize), height)
end
local function cut(part)
  local middle = part.ExtentsCFrame.Position
  local pieces = geometry:FragmentAsync(part, {
    middle + Vector3.xAxis * 0.25,
    middle + Vector3.xAxis * 0.75,
  })
  local made = {}
  for _, piece in pieces do
    table.insert(made, piece.Instance)
  end
  table.sort(made, function(a, b)
    return a.ExtentsCFrame.Position.X < b.ExtentsCFrame.Position.X
  end)
  return made
end
local function solid(size, shape)
  local part = Instance.new("Part")
  part.Shape = shape
  part.Size = size
  part.Anchored = true
  part.Position = center
  part.Parent = workspace
  return part
end
local shapes = {
  block = Enum.PartType.Block,
  wedge = Enum.PartType.Wedge,
  corner = Enum.PartType.CornerWedge,
}
for _, name in { "block", "wedge", "corner" } do
  local pieces = cut(solid(Vector3.new(4, 6, 8), shapes[name]))
  for i, piece in pieces do
    report(name .. i, piece)
  end
  local copy = pieces[1]:Clone()
  copy.Size *= 2
  report(name .. " copy", copy)
  local applied = geometry:SweepPartAsync(solid(Vector3.one, Enum.PartType.Block), { CFrame.new(center), CFrame.new(center + Vector3.xAxis) })
  applied:ApplyMesh(pieces[1])
  report(name .. " applied", applied)
  for _, child in workspace:GetChildren() do
    if child:IsA("BasePart") and (child.Position - center).Magnitude < 60 then
      child:Destroy()
    end
  end
end
log("done")
