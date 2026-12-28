local assets = game:GetService("AssetService")
local owned = {}
local function prism(outline, fan)
  local mesh = assets:CreateEditableMesh()
  local front, back = {}, {}
  for i, p in outline do
    front[i] = mesh:AddVertex(Vector3.new(p[1], p[2], 2))
    back[i] = mesh:AddVertex(Vector3.new(p[1], p[2], 0))
  end
  for _, t in fan do
    mesh:AddTriangle(front[t[1]], front[t[2]], front[t[3]])
    mesh:AddTriangle(back[t[1]], back[t[3]], back[t[2]])
  end
  for i = 1, #outline do
    local j = i % #outline + 1
    mesh:AddTriangle(back[i], back[j], front[j])
    mesh:AddTriangle(back[i], front[j], front[i])
  end
  return mesh
end
local shapes = {
  { "L6", 6, 6, { { 0, 0 }, { 6, 0 }, { 6, 1 }, { 1, 1 }, { 1, 6 }, { 0, 6 } }, { { 1, 2, 3 }, { 1, 3, 4 }, { 1, 4, 5 }, { 1, 5, 6 } } },
  { "Lthick", 8, 8, { { 0, 0 }, { 8, 0 }, { 8, 3 }, { 2, 3 }, { 2, 8 }, { 0, 8 } }, { { 1, 2, 3 }, { 1, 3, 4 }, { 1, 4, 5 }, { 1, 5, 6 } } },
  { "Llong", 12, 4, { { 0, 0 }, { 12, 0 }, { 12, 1 }, { 1, 1 }, { 1, 4 }, { 0, 4 } }, { { 1, 2, 3 }, { 1, 3, 4 }, { 1, 4, 5 }, { 1, 5, 6 } } },
  { "U", 8, 6, { { 0, 0 }, { 8, 0 }, { 8, 6 }, { 6, 6 }, { 6, 2 }, { 2, 2 }, { 2, 6 }, { 0, 6 } }, { { 1, 2, 5 }, { 2, 3, 4 }, { 2, 4, 5 }, { 1, 5, 6 }, { 1, 6, 8 }, { 6, 7, 8 } } },
  { "stairs", 9, 6, { { 0, 0 }, { 9, 0 }, { 9, 2 }, { 6, 2 }, { 6, 4 }, { 3, 4 }, { 3, 6 }, { 0, 6 } }, { { 1, 2, 3 }, { 1, 3, 4 }, { 1, 4, 5 }, { 1, 5, 6 }, { 1, 6, 7 }, { 1, 7, 8 } } },
}
local ok, err = pcall(function()
  local x = 0
  for _, shape in shapes do
    local name, width, height = shape[1], shape[2], shape[3]
    local mesh = prism(shape[4], shape[5])
    for _, fidelity in { "Default", "PreciseConvexDecomposition" } do
      local part = assets:CreateMeshPartAsync(Content.fromObject(mesh), { CollisionFidelity = Enum.CollisionFidelity[fidelity] })
      owned[#owned + 1] = part
      part.Anchored = true
      x += 40
      local at = Vector3.new(x, 1500, 7000)
      part.CFrame = CFrame.new(at)
      part.Parent = workspace
      task.wait()
      local params = RaycastParams.new()
      params.FilterType = Enum.RaycastFilterType.Include
      params.FilterDescendantsInstances = { part }
      local down = {}
      for i = 0, width * 2 - 1 do
        local hit = workspace:Raycast(at + Vector3.new(0.25 + i / 2, 40, 1), Vector3.new(0, -80, 0), params)
        down[#down + 1] = hit and string.format("%.3f", hit.Position.Y - at.Y) or "-"
      end
      log("BE-024 concave " .. name .. " " .. fidelity .. " down", table.concat(down, " "))
      local side = {}
      for i = 0, height * 2 - 1 do
        local hit = workspace:Raycast(at + Vector3.new(40, 0.25 + i / 2, 1), Vector3.new(-80, 0, 0), params)
        side[#side + 1] = hit and string.format("%.3f", hit.Position.X - at.X) or "-"
      end
      log("BE-024 concave " .. name .. " " .. fidelity .. " side", table.concat(side, " "))
    end
  end
end)
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
if not ok then
  log("ABORT", tostring(err))
end
log("done")
