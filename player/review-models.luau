-- A presentation copy of the actual completed parts. Never clone scripts,
-- lights or physics from the build into the editor.
local players = game:GetService("Players")
local player = players.LocalPlayer
local previews = {}
local V, CF = Vector3.new, CFrame.new
local slate, gold, grass =
  Color3.fromRGB(24, 39, 63), Color3.fromRGB(255, 218, 88), Color3.fromRGB(104, 182, 130)

local function miniature(id, source)
  local parts = source:GetChildren()
  if #parts == 0 then
    return
  end
  local origin = parts[1].CFrame
  local low, high = Vector3.zero, Vector3.zero
  local geometry = {}
  for _, part in parts do
    local center = origin:PointToObjectSpace(part.Position)
    local half = part.Size * 0.5
    local a, b = center - half, center + half
    low = V(math.min(low.X, a.X), math.min(low.Y, a.Y), math.min(low.Z, a.Z))
    high = V(math.max(high.X, b.X), math.max(high.Y, b.Y), math.max(high.Z, b.Z))
    table.insert(geometry, { source = part, center = center })
  end
  local size = high - low
  local scale = 2.35 / math.max(size.X, size.Y, size.Z, 1)
  local base = V((low.X + high.X) / 2, low.Y, (low.Z + high.Z) / 2)
  local model = Instance.new("Model")
  model.Name = "ReviewModel" .. id
  local pieces = {}
  local function piece(name, offset, dimensions, tint, material)
    local p = Instance.new("Part")
    p.Name = name
    p.Anchored = true
    p.CanCollide = false
    p.CanTouch = false
    p.CanQuery = false
    p.CastShadow = false
    p.Color = tint
    p.Size = dimensions
    p.Material = material or Enum.Material.SmoothPlastic
    p.Parent = model
    pieces[p] = CF(offset)
  end
  local w, d = math.max(1.5, size.X * scale + 0.36), math.max(1.2, size.Z * scale + 0.36)
  piece("Base", V(0, -0.21, 0), V(w, 0.19, d), slate)
  piece("Trim", V(0, -0.11, 0), V(w + 0.04, 0.06, d + 0.04), gold, Enum.Material.Neon)
  piece("Ground", V(0, -0.04, 0), V(w - 0.07, 0.08, d - 0.07), grass)
  for _, g in geometry do
    local p = g.source
    piece(p.Name, (g.center - base) * scale, p.Size * scale, p.Color, p.Material)
  end
  return { id = id, model = model, pieces = pieces, age = 0 }
end

-- Lift the diorama just clear of the open controls. Project one camera-up
-- stud at this depth so the gap stays constant as the player zooms.
local function place(preview, head, camera, owner, lateral, dt)
  local visible = head
    and not player:GetAttribute("EditorHidden")
    and (head.Position - camera.CFrame.Position).Magnitude <= 60
  if not visible then
    if preview.model.Parent then
      preview.model.Parent = nil
    end
    return
  end
  local reduced = player:GetAttribute("BananaReducedMotion")
  preview.age = math.min(1, preview.age + dt / 0.32)
  if reduced then
    preview.age = 1
  end
  local remaining = (1 - preview.age) ^ 3
  local center = head.Position
    + V(0, 3.25 - remaining * 0.64, 0)
    + camera.CFrame.RightVector * lateral
  local lift = 0
  local up = camera.CFrame.UpVector
  if player:GetAttribute("CardOwner") == owner then
    local base = camera:WorldToViewportPoint(center)
    local top = camera:WorldToViewportPoint(head.Position).Y - player:GetAttribute("CardHeight")
    local pixels = base.Y - camera:WorldToViewportPoint(center + up).Y
    if pixels > 0 then
      lift = math.max(0, (base.Y - top) / pixels + 0.85)
    end
  end
  preview.lift = reduced and lift
    or (preview.lift or 0) + (lift - (preview.lift or 0)) * math.min(1, dt * 24)
  if math.abs(lift - preview.lift) < 0.001 then
    preview.lift = lift
  end
  local frame = CF(center + up * preview.lift)
    * camera.CFrame.Rotation
    * CFrame.Angles(0.32, -0.48 - remaining * 0.55, 0)
  if frame ~= preview.frame then
    preview.frame = frame
    for p, offset in preview.pieces do
      p.CFrame = frame * offset
    end
  end
  if not preview.model.Parent then
    preview.model.Parent = workspace
  end
end

game:GetService("RunService").Heartbeat:Connect(function(dt)
  local camera = workspace.CurrentCamera
  if not camera then
    return
  end
  for index, name in { "Pip", "Reef" } do
    local builder = players:FindFirstChild(name)
    local id = builder and builder:GetAttribute("ReviewJob")
    local preview = previews[index]
    if preview and preview.id ~= id then
      preview.model:Destroy()
      previews[index] = nil
      preview = nil
    end
    if id and id > 0 then
      if not preview then
        local source = workspace:FindFirstChild("CrewBuild" .. id)
        if not source then
          continue
        end
        preview = miniature(id, source)
        if not preview then
          continue
        end
        previews[index] = preview
      end
      local owner = builder
      local lateral = 0
      if builder:GetAttribute("ArchitectReview") then
        owner = players:FindFirstChild("Alma")
        local other = players:FindFirstChild(index == 1 and "Reef" or "Pip")
        if other and other:GetAttribute("ArchitectReview") then
          lateral = index == 1 and -1.65 or 1.65
        end
      end
      local character = owner and owner.Character
      place(
        preview,
        character and character:FindFirstChild("Head"),
        camera,
        owner == builder and index or 0,
        lateral,
        dt
      )
    end
  end
end)
