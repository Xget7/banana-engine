local player = game:GetService("Players").LocalPlayer
local gui = player:WaitForChild("PlayerGui")
local source = game:GetService("ReplicatedStorage"):WaitForChild("CityWorkerCard")
local http = game:GetService("HttpService")
local rgb, px = Color3.fromRGB, UDim2.fromOffset
local white, mist, mint = rgb(255, 255, 255), rgb(230, 241, 255), rgb(115, 252, 179)
local plans = {
  tree = {
    "Potted tree",
    "Set a clay pot 3 studs wide.",
    "Plant a trunk with a side branch.",
    "Add two layers of green leaves.",
    "Players can walk through the tree.",
  },
  bench = {
    "Park bench",
    "Space the legs 4 studs apart.",
    "Lay three planks for the seat.",
    "Fit a slatted back on two braces.",
    "Decorative only. Players can’t sit on it.",
  },
  lights = {
    "Street lights",
    "Raise a post nearly 6 studs tall.",
    "Fit a gold ring and a crossbar.",
    "Light a lamp at each end.",
    "Warm light reaches up to 14 studs.",
  },
  path = {
    "Lighted path",
    "Lay four gray tiles in a row.",
    "Make the path 4 studs wide.",
    "Light both edges with blue strips.",
    "Players walk on the ground below.",
  },
}
local width = 238
local current, anchor, glass
local function round(item, radius)
  local corner = Instance.new("UICorner")
  corner.CornerRadius = UDim.new(0, radius)
  corner.Parent = item
end
local function line(item, transparency)
  local stroke = Instance.new("UIStroke")
  stroke.ApplyStrokeMode = Enum.ApplyStrokeMode.Border
  stroke.Color = white
  stroke.Thickness = 1
  stroke.Transparency = transparency
  stroke.Parent = item
end
local function label(name, text, x, y, w, h, size, bold, color, center, button)
  local item = Instance.new(button and "TextButton" or "TextLabel")
  item.Name = name
  item.Position = px(x, y)
  item.Size = px(w, h)
  item.BackgroundTransparency = 1
  item.Text = text
  item.TextColor3 = color or white
  item.Font = bold and Enum.Font.BuilderSansBold or Enum.Font.BuilderSansMedium
  item.TextSize = size
  item.TextXAlignment = center and Enum.TextXAlignment.Center or Enum.TextXAlignment.Left
  item.Parent = glass
  return item
end
local function button(name, text, x, y, w, h, click, accent)
  local item =
    label(name, text, x, y, w, h, 12, true, accent and rgb(8, 35, 28) or white, true, true)
  item.BackgroundColor3 = accent and mint or white
  item.BackgroundTransparency = accent and 0.04 or 0.85
  round(item, 7)
  if not accent then
    line(item, 0.78)
  end
  item.Activated:Connect(click)
end
local atlases = {
  tree = "rbxassetid://8900000000000001",
  bench = "rbxassetid://8900000000000002",
  lights = "rbxassetid://8900000000000003",
  path = "rbxassetid://8900000000000004",
}
local function screenshot(kind, step, full, click)
  local item = Instance.new("ImageButton")
  item.Name = full and "Preview" or "Shot" .. step
  item.Position = full and px(12, 36) or px(12 + (step - 1) * 54, 104)
  item.Size = full and px(214, 134) or px(52, 32)
  item.BackgroundTransparency = 1
  item.Image = atlases[kind]
  item.ImageRectSize = Vector2.new(192, 120)
  item.ImageRectOffset = Vector2.new(192 * (step - 1), 0)
  round(item, 5)
  item.Activated:Connect(click)
  item.Parent = glass
end
local function draw(data, choice, shot)
  local id = data.id
  local review = id > 0 and choice == nil
  local editing = choice ~= nil
  local picking = choice == ""
  local kind = plans[choice] and choice or data.kind
  local plan = plans[kind]
  local height = (shot or picking) and 184 or (review and 222 or 196)
  current.Size = px(width, height)
  glass:ClearAllChildren()
  round(glass, 13)
  line(glass, 0.68)
  local tint = Instance.new("UIGradient")
  tint.Color = ColorSequence.new(rgb(38, 52, 79), rgb(72, 91, 132))
  tint.Transparency = NumberSequence.new(0.3, 0.46)
  tint.Rotation = 80
  tint.Parent = glass
  local function action(op, kind)
    return function()
      if current and current:GetAttribute("Turn") == data.turn then
        print(
          "CITY_WORKER "
            .. data.turn
            .. " "
            .. id
            .. " "
            .. data.slot
            .. " "
            .. op
            .. (kind and " " .. kind or "")
        )
      end
    end
  end
  local function edit(nextChoice)
    return function()
      draw(data, nextChoice)
    end
  end
  label("Title", picking and "Replace " .. plan[1]:lower() or plan[1], 12, 8, 158, 20, 15, true)
  if shot then
    button("close-shot", "Back", 174, 7, 52, 22, edit(choice))
    screenshot(kind, shot, true, edit(choice))
    return
  end
  if editing then
    button("back-result", "Back", 174, 7, 52, 22, edit(nil))
  elseif review then
    button("dismiss-result", "Later", 174, 7, 52, 22, action("dismiss-result"))
  elseif data.point > 0 or data.count > 1 then
    local at = data.point > 0 and "Point " .. data.point or data.slot .. " of " .. data.count
    label("Position", at, 165, 9, 64, 18, 11, true, mist, true)
  end
  if picking then
    local y = 39
    for _, key in { "tree", "bench", "lights", "path" } do
      if key ~= data.kind then
        button("choose-" .. key, plans[key][1], 12, y, width - 24, 37, edit(key))
        y += 46
      end
    end
    return
  end
  for i = 1, 3 do
    local y = 32 + (i - 1) * 18
    local mark = label("Number" .. i, tostring(i), 12, y, 16, 16, 10, true, white, true)
    mark.BackgroundColor3 = white
    mark.BackgroundTransparency = 0.82
    round(mark, 8)
    label("Step" .. i, plan[i + 1], 34, y - 1, width - 42, 18, 13, false)
  end
  label("Outcome", plan[5], 12, 84, width - 20, 17, 12, false, mist)
  for i = 1, 4 do
    screenshot(kind, i, false, function()
      draw(data, choice, i)
    end)
  end
  local cost = data.credits .. " credits"
  if review then
    local success = data.checked == true
    label(
      "Check",
      success and "All parts verified" or "Parts check failed",
      12,
      139,
      112,
      17,
      11,
      true,
      success and mint or rgb(255, 206, 134)
    )
    label("Time", string.format("%.1f s", data.duration), 132, 139, 39, 17, 11, false, mist, true)
    label("Cost", cost, 173, 139, 56, 17, 11, false, mist, true)
    button("accept-result", "Accept", 12, 160, 68, 25, action("accept-result"), true)
    button("edit-result", "Edit", 85, 160, 68, 25, edit(""))
    button("reject-result", "Reject", 158, 160, 68, 25, action("reject-result"))
    button("check-result", "Test parts", 12, 189, 214, 24, action("check-result"))
    return
  end
  label("Cost", "Est. " .. cost, 12, 139, 214, 17, 12, false, mist)
  if editing then
    button("replace-result", "Replace", 12, 160, 214, 26, action("replace-result", choice), true)
  else
    local first, last = data.slot == 1, data.slot == data.count
    local build = data.count == 2 and "Build both" or "Build"
    local forward = last and "confirm-build" or "next-plan"
    button(forward, last and build or "Next plan", 12, 160, 86, 26, action(forward), true)
    button("edit-plan", "Edit", 103, 160, 54, 26, action("edit-plan"))
    local back = first and "dismiss-plan" or "back-plan"
    button(back, first and "Cancel" or "Back", 162, 160, 64, 26, action(back))
  end
end
local framed, original, applied, viewport, offset
local function release()
  if framed and framed.FieldOfView == applied then
    framed.FieldOfView = original
  end
  framed, viewport = nil, nil
end
local function place()
  if not anchor then
    return
  end
  if
    not anchor.Parent
    or not anchor.Parent.Parent
    or (not current and not anchor.Parent:GetAttribute("Building"))
  then
    release()
    anchor = nil
    return
  end
  local camera = workspace.CurrentCamera
  local view = camera.ViewportSize
  if view.X < 1 or view.Y < 1 then
    return
  end
  local rail = view.X > 920 and math.min(view.X * 0.27, 288) or 0
  local at = anchor.Position + offset
  if view ~= viewport or framed ~= camera then
    release()
    framed, viewport, original = camera, view, camera.FieldOfView
    local p = camera:WorldToViewportPoint(at)
    local dx = p.X - view.X / 2
    local limit = math.max(1, view.X / 2 - 45 - (dx < 0 and rail or 0))
    if p.Z > 0 and math.abs(dx) > limit then
      local tangent = math.tan(math.rad(original / 2)) * math.abs(dx) / limit
      camera.FieldOfView = math.min(120, math.deg(2 * math.atan(tangent)))
    end
    applied = camera.FieldOfView
  end
  if not current then
    return
  end
  local point = camera:WorldToViewportPoint(at)
  local edge = view.X <= 400 and 40 or rail + 10
  local x =
    math.clamp(point.X, edge + width / 2, math.max(edge + width / 2, view.X - width / 2 - 8))
  local shift = Vector2.new(
    (math.round(x) - point.X) / width,
    0.5 + (point.Y - math.round(point.Y)) / current.Size.Y.Offset
  )
  if current.SizeOffset ~= shift then
    current.SizeOffset = shift
  end
end
local function refresh()
  if current then
    current:Destroy()
    current, glass = nil, nil
  end
  local value = source.Value
  if value == "" then
    return
  end
  local data = http:JSONDecode(value)
  local model = workspace:WaitForChild(data.model, 3)
  local crest = model and model:WaitForChild("Crest", 3)
  if not crest or value ~= source.Value then
    return
  end
  if anchor ~= crest then
    release()
  end
  anchor = crest
  current = Instance.new("BillboardGui")
  current.Name = "WorkerCard"
  current.Adornee = crest
  offset = Vector3.new(0, 0.43, 0)
  current.StudsOffsetWorldSpace = offset
  current.Active = true
  current.AlwaysOnTop = true
  current.LightInfluence = 0
  current.ResetOnSpawn = false
  for _, name in { "Kind", "Turn", "Id", "Slot", "Point", "Checked" } do
    current:SetAttribute(name, data[string.lower(name)])
  end
  glass = Instance.new("Frame")
  glass.Name = "Glass"
  glass.Size = UDim2.fromScale(1, 1)
  glass.BackgroundColor3 = white
  glass.BorderSizePixel = 0
  glass.Active = true
  glass.Parent = current
  draw(data)
  place()
  current.Parent = gui
end
source:GetPropertyChangedSignal("Value"):Connect(refresh)
game:GetService("RunService").RenderStepped:Connect(place)
refresh()
