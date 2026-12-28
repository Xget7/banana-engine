local assets = game:GetService("AssetService")
local owned = {}
local V = Vector3.new
local function lathe(profile, around, phase, closed)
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
        local a = phase + 2 * math.pi * (j - 1) / around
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
local function bowl(around, steps, single)
  local profile = {}
  for i = 0, steps do
    local t = math.pi / 2 * i / steps
    profile[#profile + 1] = { i == 0 and 0 or 6 * math.sin(t), 3 - 6 * math.cos(t) }
  end
  if not single then
    for i = steps, 0, -1 do
      local t = math.pi / 2 * i / steps
      profile[#profile + 1] = { i == 0 and 0 or 5 * math.sin(t), 3 - 5 * math.cos(t) }
    end
  end
  return lathe(profile, around, 0, false)
end
local function torus(around, section)
  local profile = {}
  for i = 0, section - 1 do
    local t = 2 * math.pi * i / section
    profile[#profile + 1] = { 5 + 1.5 * math.cos(t), 1.5 * math.sin(t) }
  end
  return lathe(profile, around, 0, true)
end
local corner = math.sqrt(2)
local function frame()
  return lathe({ { 2 * corner, -1 }, { 4 * corner, -1 }, { 4 * corner, 1 }, { 2 * corner, 1 } }, 4, math.pi / 4, true)
end
local function openBox()
  return lathe({ { 0, -2 }, { 4 * corner, -2 }, { 4 * corner, 2 } }, 4, math.pi / 4, false)
end
local function shells()
  local points, faces = {}, {}
  for _, box in { V(-4, -1, 0), V(4, 1, 0) } do
    local p, f = lathe({ { 0, -2 }, { 2 * corner, -2 }, { 2 * corner, 2 }, { 0, 2 } }, 4, math.pi / 4, false)
    local base = #points
    for _, v in p do
      points[#points + 1] = v + box
    end
    for _, t in f do
      faces[#faces + 1] = { t[1] + base, t[2] + base, t[3] + base }
    end
  end
  return points, faces
end
local shapes = {
  { "bowl192", function() return bowl(12, 4) end },
  { "bowl768", function() return bowl(24, 8) end },
  { "bowl2048", function() return bowl(32, 16) end },
  { "torus192", function() return torus(16, 6) end },
  { "torus768", function() return torus(32, 12) end },
  { "torus2000", function() return torus(40, 25) end },
  { "frame", frame },
  { "openbox", openBox },
  { "openbowl", function() return bowl(16, 6, true) end },
  { "shells", shells },
}
local function truth(points, faces, origin, direction)
  local best
  for _, f in faces do
    local a = points[f[1]]
    local e1, e2 = points[f[2]] - a, points[f[3]] - a
    local p = direction:Cross(e2)
    local det = e1:Dot(p)
    if math.abs(det) > 1e-9 then
      local s = origin - a
      local u = s:Dot(p) / det
      local q = s:Cross(e1)
      local v = direction:Dot(q) / det
      local t = e2:Dot(q) / det
      if u >= -1e-6 and v >= -1e-6 and u + v <= 1 + 1e-6 and t > 0 and (not best or t < best) then
        best = t
      end
    end
  end
  return best and origin + direction * best
end
local function h(x)
  if not x then
    return "-"
  end
  x = math.round(x * 100) / 100
  return string.format("%.2f", x == 0 and 0 or x)
end
local ok, err = pcall(function()
  local made = {}
  local slot = 0
  for _, shape in shapes do
    local name = shape[1]
    local points, faces = shape[2]()
    local mesh = assets:CreateEditableMesh()
    local ids = {}
    for i, p in points do
      ids[i] = mesh:AddVertex(p)
    end
    for _, f in faces do
      mesh:AddTriangle(ids[f[1]], ids[f[2]], ids[f[3]])
    end
    for _, fidelity in { "PreciseConvexDecomposition", "Default" } do
      slot += 1
      local tag = name .. " " .. (fidelity == "Default" and "default" or "precise")
      local part = assets:CreateMeshPartAsync(Content.fromObject(mesh), { CollisionFidelity = Enum.CollisionFidelity[fidelity] })
      owned[#owned + 1] = part
      part.Anchored = true
      local at = V(14000 + (slot % 5) * 40, 1500, 7000 + (slot // 5) * 40)
      part.CFrame = CFrame.new(at)
      part.Parent = workspace
      task.wait()
      made[#made + 1] = { tag, part, at }
      local params = RaycastParams.new()
      params.FilterType = Enum.RaycastFilterType.Include
      params.FilterDescendantsInstances = { part }
      local half = part.Size / 2
      log("BE-024 decomposition " .. tag .. " mesh triangles=" .. #faces .. " size=" .. h(part.Size.X) .. "," .. h(part.Size.Y) .. "," .. h(part.Size.Z))
      local rays, off, worst, lost, extra = 0, 0, 0, 0, 0
      local function cast(local_origin, direction, axis)
        local hit = workspace:Raycast(at + local_origin, direction * 80, params)
        local got = hit and hit.Position - at
        local want = truth(points, faces, local_origin, direction)
        rays += 1
        if got and want then
          local d = math.abs(got[axis] - want[axis])
          worst = math.max(worst, d)
          if d > 0.05 then
            off += 1
          end
        elseif want then
          lost += 1
        elseif got then
          extra += 1
        end
        return h(got and got[axis])
      end
      local function grid(count, i, extent)
        return ((i - 1) / (count - 1) * 1.9 - 0.95) * extent + 0.013
      end
      for _, pass in { { "down", 40, V(0, -1, 0) }, { "up", -40, V(0, 1, 0) } } do
        for row = 1, 7 do
          local out = {}
          for col = 1, 9 do
            out[col] = cast(V(grid(9, col, half.X), pass[2], grid(7, row, half.Z)), pass[3], "Y")
          end
          log("BE-024 decomposition " .. tag .. " " .. pass[1] .. " " .. row, table.concat(out, " "))
        end
      end
      for row = 1, 3 do
        local out = {}
        for col = 1, 9 do
          out[col] = cast(V(40, grid(9, col, half.Y), grid(3, row, half.Z) * 0.6), V(-1, 0, 0), "X")
        end
        log("BE-024 decomposition " .. tag .. " side " .. row, table.concat(out, " "))
      end
      log("BE-024 decomposition " .. tag .. " surface rays=" .. rays .. " off=" .. off .. " worst=" .. h(worst) .. " lost=" .. lost .. " extra=" .. extra)
    end
    mesh:Destroy()
  end
  local dropped = {}
  for _, entry in made do
    local tag, part, at = entry[1], entry[2], entry[3]
    local half = part.Size / 2
    for i, offset in { V(0.013, 0, 0.017), V(half.X * 0.5, 0, 0.13), V(0.13, 0, half.Z * 0.7) } do
      local box = Instance.new("Part")
      owned[#owned + 1] = box
      box.Size = V(0.6, 0.6, 0.6)
      box.CFrame = CFrame.new(at + offset + V(0, half.Y + 1.5 + i * 0.01, 0))
      box.Parent = workspace
      dropped[#dropped + 1] = { tag, i, box, at }
    end
  end
  task.wait(4)
  local rest = {}
  for _, entry in dropped do
    local tag, i, box, at = entry[1], entry[2], entry[3], entry[4]
    local p = box.Position - at
    local list = rest[tag] or {}
    rest[tag] = list
    list[i] = p.Y < -20 and "fell" or h(math.round(p.Y * 10) / 10)
  end
  for _, entry in made do
    log("BE-024 decomposition " .. entry[1] .. " rest", table.concat(rest[entry[1]], " "))
  end
end)
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
if not ok then
  log("ABORT", tostring(err))
end
log("done")
