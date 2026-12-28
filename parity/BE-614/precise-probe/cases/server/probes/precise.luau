local assets = game:GetService("AssetService")
local owned = {}
local V = Vector3.new
local function lathe(profile, around, closed)
  local points, faces, rings = {}, {}, {}
  local function point(p)
    points[#points + 1] = p
    return #points
  end
  for i, p in profile do
    local ring = {}
    if p[1] == 0 then
      local at = point(V(0, p[2], 0))
      for j = 1, around do
        ring[j] = at
      end
    else
      for j = 1, around do
        local a = 2 * math.pi * (j - 1) / around
        ring[j] = point(V(p[1] * math.cos(a), p[2], p[1] * math.sin(a)))
      end
    end
    rings[i] = ring
  end
  local function face(a, b, c)
    if a ~= b and b ~= c and c ~= a then
      faces[#faces + 1] = { a, b, c }
    end
  end
  for i = 1, closed and #profile or #profile - 1 do
    local low, high = rings[i], rings[i % #profile + 1]
    for j = 1, around do
      local k = j % around + 1
      face(low[j], high[j], high[k])
      face(low[j], high[k], low[k])
    end
  end
  return points, faces
end
local function bowl()
  local profile = {}
  for i = 0, 4 do
    local t = math.pi / 2 * i / 4
    profile[#profile + 1] = { i == 0 and 0 or 6 * math.sin(t), 3 - 6 * math.cos(t) }
  end
  for i = 4, 0, -1 do
    local t = math.pi / 2 * i / 4
    profile[#profile + 1] = { i == 0 and 0 or 5 * math.sin(t), 3 - 5 * math.cos(t) }
  end
  return lathe(profile, 12, false)
end
local function torus()
  local profile = {}
  for i = 0, 5 do
    local t = 2 * math.pi * i / 6
    profile[#profile + 1] = { 5 + 1.5 * math.cos(t), 1.5 * math.sin(t) }
  end
  return lathe(profile, 16, true)
end
local function ell()
  local outline = { { -4, -4 }, { 4, -4 }, { 4, 0 }, { 0, 0 }, { 0, 4 }, { -4, 4 } }
  local points, faces = {}, {}
  for _, y in { -2, 2 } do
    for _, p in outline do
      points[#points + 1] = V(p[1], y, p[2])
    end
  end
  for _, t in { { 1, 2, 3 }, { 1, 3, 4 }, { 1, 4, 5 }, { 1, 5, 6 } } do
    faces[#faces + 1] = { t[1], t[2], t[3] }
    faces[#faces + 1] = { t[1] + 6, t[3] + 6, t[2] + 6 }
  end
  for i = 1, 6 do
    local j = i % 6 + 1
    faces[#faces + 1] = { i, i + 6, j + 6 }
    faces[#faces + 1] = { i, j + 6, j }
  end
  return points, faces
end
local function outward(points, faces)
  local volume = 0
  for _, f in faces do
    volume += points[f[1]]:Dot(points[f[2]]:Cross(points[f[3]]))
  end
  if volume < 0 then
    for _, f in faces do
      f[2], f[3] = f[3], f[2]
    end
  end
  return points, faces
end
local shapes = {
  { "bowl192", bowl, { wall = V(0, -2.5, 0), side = V(3.89, -0.89, 0), hollow = V(0, 0, 0) } },
  { "torus192", torus, { wall = V(5, 0, 0), side = V(0, 0, 5), hollow = V(0, 0, 0) } },
  { "ell", ell, { wall = V(-2, 0, -2), side = V(2, 0, -2), hollow = V(2, 0, 2) } },
}
local function h(x)
  if not x then
    return "-"
  end
  x = math.round(x * 100) / 100
  return string.format("%.2f", x == 0 and 0 or x)
end
local function h1(x)
  return h(math.round(x * 10) / 10)
end
local function make(class, props)
  local i = Instance.new(class)
  owned[#owned + 1] = i
  for k, v in props do
    i[k] = v
  end
  i.Parent = props.Parent or workspace
  return i
end
local function hold(part)
  local attachment = make("Attachment", { Parent = part })
  make("AlignPosition", {
    Parent = part,
    Mode = Enum.PositionAlignmentMode.OneAttachment,
    Attachment0 = attachment,
    Position = attachment.WorldPosition,
    RigidityEnabled = true,
  })
  make("AlignOrientation", {
    Parent = part,
    Mode = Enum.OrientationAlignmentMode.OneAttachment,
    Attachment0 = attachment,
    CFrame = attachment.WorldCFrame,
    RigidityEnabled = true,
  })
end
local function rays(tag, part)
  local params = RaycastParams.new()
  params.FilterType = Enum.RaycastFilterType.Include
  params.FilterDescendantsInstances = { part }
  local half, at = part.Size / 2, part.Position
  for row = 1, 7 do
    local out = {}
    for col = 1, 9 do
      local x = ((col - 1) / 8 * 1.9 - 0.95) * half.X + 0.013
      local z = ((row - 1) / 6 * 1.9 - 0.95) * half.Z + 0.013
      local hit = workspace:Raycast(at + V(x, 40, z), V(0, -80, 0), params)
      out[col] = h(hit and hit.Position.Y - at.Y)
    end
    log("BE-024 precise " .. tag .. " down " .. row, table.concat(out, " "))
  end
end
local function queries(tag, part, spots)
  local at = part.Position
  local overlap = OverlapParams.new()
  overlap.FilterType = Enum.RaycastFilterType.Include
  overlap.FilterDescendantsInstances = { part }
  local cast = RaycastParams.new()
  cast.FilterType = Enum.RaycastFilterType.Include
  cast.FilterDescendantsInstances = { part }
  for _, name in { "wall", "side", "hollow" } do
    local point = at + spots[name]
    local small = make("Part", { Size = V(0.2, 0.2, 0.2), Anchored = true, CanCollide = false, CFrame = CFrame.new(point) })
    local down = workspace:Raycast(point, V(0, -20, 0), cast)
    log(
      "BE-024 precise " .. tag .. " " .. name,
      "box=" .. #workspace:GetPartBoundsInBox(CFrame.new(point), V(0.2, 0.2, 0.2), overlap),
      "inpart=" .. #workspace:GetPartsInPart(small, overlap),
      "radius=" .. #workspace:GetPartBoundsInRadius(point, 0.1, overlap),
      "rayfrom=" .. h(down and down.Position.Y - at.Y)
    )
    small:Destroy()
  end
end
local ok, err = pcall(function()
  local made = {}
  local slot = 0
  for _, shape in shapes do
    local name, spots = shape[1], shape[3]
    local points, faces = outward(shape[2]())
    local mesh = assets:CreateEditableMesh()
    local ids = {}
    for i, p in points do
      ids[i] = mesh:AddVertex(p)
    end
    for _, f in faces do
      mesh:AddTriangle(ids[f[1]], ids[f[2]], ids[f[3]])
    end
    for _, fidelity in { "PreciseConvexDecomposition", "Default" } do
      for _, anchored in { true, false } do
        slot += 1
        local tag = name .. " " .. (fidelity == "Default" and "default" or "precise") .. " " .. (anchored and "anchored" or "moving")
        local part = assets:CreateMeshPartAsync(Content.fromObject(mesh), { CollisionFidelity = Enum.CollisionFidelity[fidelity] })
        owned[#owned + 1] = part
        part.Anchored = true
        part.CFrame = CFrame.new(16000 + (slot % 4) * 40, 1500, 9000 + (slot // 4) * 40)
        part.Parent = workspace
        task.wait()
        if not anchored then
          hold(part)
          part.Anchored = false
        end
        made[#made + 1] = { tag, part, spots, anchored, part.Position }
      end
    end
    mesh:Destroy()
  end
  task.wait(0.2)
  for _, entry in made do
    rays(entry[1], entry[2])
    queries(entry[1], entry[2], entry[3])
  end
  for _, entry in made do
    local tag, part, spots, anchored = entry[1], entry[2], entry[3], entry[4]
    if anchored then
      hold(part)
      part.Anchored = false
      task.wait()
      rays(tag .. " loosened", part)
      queries(tag .. " loosened", part, spots)
      part.Anchored = true
      task.wait()
      rays(tag .. " again", part)
      queries(tag .. " again", part, spots)
    end
  end
  local dropped = {}
  for _, entry in made do
    local tag, part, spots = entry[1], entry[2], entry[3]
    local half, at = part.Size / 2, part.Position
    for i, offset in { V(0.013, 0, 0.017), V(half.X * 0.75, 0, 0.13), V(-half.X * 0.5, 0, -half.Z * 0.5) } do
      local ball = make("Part", { Shape = Enum.PartType.Ball, Size = V(0.8, 0.8, 0.8), CFrame = CFrame.new(at + offset + V(0, half.Y + 1.5, 0)) })
      dropped[#dropped + 1] = { tag, i, ball, part }
    end
  end
  task.wait(4)
  for _, entry in made do
    local tag, part, home = entry[1], entry[2], entry[5]
    local moved = part.Position - home
    log("BE-024 precise " .. tag .. " drift", h1(moved.X) .. "," .. h1(moved.Y) .. "," .. h1(moved.Z))
  end
  local function rest(list)
    local rows, order = {}, {}
    for _, entry in list do
      local tag, i, object, part = entry[1], entry[2], entry[3], entry[4]
      if not rows[tag] then
        rows[tag] = {}
        order[#order + 1] = tag
      end
      local p = object.Position - part.Position
      rows[tag][i] = p.Magnitude > 20 and "fell" or (h1(p.X) .. "," .. h1(p.Y) .. "," .. h1(p.Z))
    end
    return rows, order
  end
  local rows, order = rest(dropped)
  for _, tag in order do
    log("BE-024 precise " .. tag .. " rest", table.concat(rows[tag], " "))
  end
  for _, entry in dropped do
    entry[3]:Destroy()
  end
  local buried = {}
  for _, entry in made do
    local tag, part, spots = entry[1], entry[2], entry[3]
    local box = make("Part", { Size = V(0.4, 0.4, 0.4), CFrame = CFrame.new(part.Position + spots.wall) })
    buried[#buried + 1] = { tag, 1, box, part }
  end
  task.wait(1)
  rows, order = rest(buried)
  for _, tag in order do
    log("BE-024 precise " .. tag .. " buried", rows[tag][1])
  end
end)
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
if not ok then
  log("ABORT", tostring(err))
end
log("done")
