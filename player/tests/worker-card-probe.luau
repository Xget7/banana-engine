local http = game:GetService("HttpService")
local gui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
local card
local previous = "{}"

local function watch(child)
  if child.Name == "WorkerCard" and child:IsA("BillboardGui") then
    card = child
  end
end

gui.ChildAdded:Connect(watch)
gui.ChildRemoved:Connect(function(child)
  if child == card then
    card = nil
  end
end)
for _, child in gui:GetChildren() do
  watch(child)
end

local function helmetBounds(camera, model)
  local left, top, right, bottom = math.huge, math.huge, -math.huge, -math.huge
  for _, name in { "Brim", "Helmet", "Crest" } do
    local part = model:FindFirstChild(name)
    if not part then
      return
    end
    for _, x in { -1, 1 } do
      for _, y in { -1, 1 } do
        for _, z in { -1, 1 } do
          local corner = part.CFrame * (part.Size * Vector3.new(x, y, z) / 2)
          local p = camera:WorldToViewportPoint(corner)
          if p.Z <= 0 then
            return
          end
          left, top = math.min(left, p.X), math.min(top, p.Y)
          right, bottom = math.max(right, p.X), math.max(bottom, p.Y)
        end
      end
    end
  end
  return { math.floor(left), math.floor(top), math.ceil(right), math.ceil(bottom) }
end

local function snapshot()
  local camera = workspace.CurrentCamera
  if not camera or not card or not card.Enabled then
    return
  end
  local helmet = card.Adornee
  local glass = card:FindFirstChild("Glass")
  if
    not helmet
    or not helmet:IsA("BasePart")
    or not helmet.Parent
    or not glass
    or not glass.Visible
  then
    return
  end
  local title = glass:FindFirstChild("Title")
  if not title then
    return
  end
  local position = helmet.Position
  local point = camera:WorldToViewportPoint(position + card.StudsOffsetWorldSpace)
  if point.Z <= 0.05 then
    return
  end
  local size, shift = card.Size, card.SizeOffset
  local w, h = size.X.Offset, size.Y.Offset
  local left = point.X + w * (shift.X - 0.5)
  local top = point.Y - h * (shift.Y + 0.5)
  local viewport = camera.ViewportSize
  if
    w <= 0
    or h <= 0
    or left + w <= 0
    or top + h <= 0
    or left >= viewport.X
    or top >= viewport.Y
  then
    return
  end
  local steps, buttons = {}, {}
  local textSize
  for i = 1, 3 do
    local step = glass:FindFirstChild("Step" .. i)
    if step and step.Visible then
      table.insert(steps, step.Text)
      textSize = textSize or step.TextSize
    end
  end
  local outcome = glass:FindFirstChild("Outcome")
  local check = glass:FindFirstChild("Check")
  local cost = glass:FindFirstChild("Cost")
  local shots, loaded = {}, 0
  local origin = glass.AbsolutePosition
  for _, child in glass:GetChildren() do
    if child:IsA("GuiButton") and child.Visible then
      local center = child.AbsolutePosition - origin + child.AbsoluteSize * 0.5
      buttons[child.Name] = { math.round(left + center.X), math.round(top + center.Y) }
      if child:IsA("ImageButton") then
        local offset, crop = child.ImageRectOffset, child.ImageRectSize
        shots[child.Name] = {
          image = child.Image,
          rect = { offset.X, offset.Y, crop.X, crop.Y },
          width = child.AbsoluteSize.X,
          height = child.AbsoluteSize.Y,
        }
        if child.IsLoaded then
          loaded += 1
        end
      end
    end
  end
  return http:JSONEncode({
    kind = card:GetAttribute("Kind"),
    id = card:GetAttribute("Id") or 0,
    turn = card:GetAttribute("Turn"),
    slot = card:GetAttribute("Slot"),
    point = card:GetAttribute("Point") or 0,
    checked = card:GetAttribute("Checked") or false,
    checkText = check and check.Visible and check.Text or "",
    cost = cost and cost.Visible and cost.Text or "",
    shots = shots,
    loaded = loaded,
    worker = helmet.Parent.Name,
    adornee = { position.X, position.Y, position.Z },
    helmetBounds = helmetBounds(camera, helmet.Parent),
    title = title.Text,
    steps = steps,
    outcome = outcome and outcome.Visible and outcome.Text or "",
    titleSize = title.TextSize,
    textSize = textSize or (outcome and outcome.TextSize) or 0,
    rect = { math.round(left), math.round(top), w, h },
    buttons = buttons,
  })
end

game:GetService("RunService").RenderStepped:Connect(function()
  local current = snapshot() or "{}"
  if current ~= previous then
    previous = current
    print("CITY_CARD " .. current)
  end
end)
