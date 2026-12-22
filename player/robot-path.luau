local frames = game:GetService("RunService")
local players = game:GetService("Players")
local debris = game:GetService("Debris")
local rgb, V, CF = Color3.fromRGB, Vector3.new, CFrame.new
local tube, ball = Enum.PartType.Cylinder, Enum.PartType.Ball
local ink, steel, white = rgb(48, 52, 66), rgb(120, 126, 142), rgb(244, 245, 250)
local wood, orange, red, green =
  rgb(158, 108, 66), rgb(255, 150, 40), rgb(255, 69, 58), rgb(70, 220, 120)
local dark = rgb(58, 62, 74)
local flat = CFrame.Angles(0, 0, math.rad(90))
local function face(degrees)
  return CFrame.Angles(0, math.rad(degrees), 0)
end

local stops = { queue = 14, work = 3, check = -8, review = -15 }
local order = { "queue", "work", "check", "review" }
local now = rgb(214, 218, 228)
local reached = { greet = 1, work = 2, asks = 2, stuck = 2, check = 3, review = 4, done = 4 }
local labels = { greet = "Got it", asks = "Needs you" }
local tones = { greet = white, work = rgb(122, 182, 232), asks = rgb(255, 159, 67) }
local repair = rgb(225, 188, 41)
local spacing = 9
local speed = 8
local depth = 7

local stations = {
  interviewer = {
    short = true,
    color = white,
    build = function(add)
      add(V(3.4, 2.2, 0.2), CF(0, 3.2, 3), white)
      for i, width in { 2.4, 1.8, 2.2 } do
        add(V(width, 0.18, 0.06), CF((2.4 - width) / 2, 4.2 - i * 0.5, 2.86), ink)
      end
      add(V(0.2, 2.2, 0.2), CF(0, 1.1, 3.05), steel)
    end,
    beats = {
      { V(1.8, 0, -1.6), 180, "talk", 3 },
      { V(-1.8, 0, -1.6), 180, "listen", 2.4 },
      { V(0, 0, 1.2), 0, "sketch", 3 },
    },
  },
  designer = {
    short = true,
    color = rgb(255, 122, 168),
    build = function(add)
      add(V(3.2, 2.6, 0.2), CF(0, 3.2, 3), white)
      for i, color in { rgb(255, 122, 168), rgb(255, 200, 50), rgb(64, 224, 255) } do
        add(V(0.8, 0.5 + i * 0.35, 0.06), CF(1.7 - i * 0.85, 2.3 + i * 0.18, 2.86), color)
      end
      for _, x in { -1.1, 1.1 } do
        add(V(0.2, 4.6, 0.2), CF(x, 2.3, 3.2) * CFrame.Angles(math.rad(8), 0, 0), wood)
      end
    end,
    beats = {
      { V(0.7, 0, 1), 0, "sketch", 3.4 },
      { V(0, 0, -2), 0, "listen", 1.8 },
      { V(-0.8, 0, 1), 0, "sketch", 3.4 },
    },
  },
  planner = {
    short = true,
    color = white,
    build = function(add)
      add(V(4, 0.2, 1.8), CF(1.6, 2.1, 2.6), wood)
      add(V(3.2, 0.06, 1.3), CF(1.6, 2.24, 2.6), white)
      for _, x in { 0, 3.2 } do
        add(V(0.2, 2, 1.4), CF(x, 1, 2.6), ink)
      end
      add(V(2.8, 2.4, 0.2), CF(-3, 3.3, 3), dark)
      for i = 0, 5 do
        add(V(0.65, 0.65, 0.06), CF(-2.15 - i % 3 * 0.85, 3.8 - i // 3 * 0.95, 2.86), white)
      end
    end,
    beats = {
      { V(1.6, 0, 0.9), 0, "type", 3.2 },
      { V(-3, 0, 1.1), 0, "sketch", 2.6 },
      { V(-0.6, 0, -1.4), 0, "listen", 1.6 },
    },
  },
  models = {
    color = rgb(255, 128, 28),
    build = function(add)
      for i, place in { V(4.2, 0.6, 1.6), V(5.5, 0.6, 1.8), V(4.8, 1.8, 1.7) } do
        add(V(1.2, 1.2, 1.2), CF(place) * face(i * 9), i == 3 and orange or steel)
      end
      add(V(3.2, 1.7, 1.8), CF(-2, 0.85, 2.6), wood)
      add(V(1.2, 0.9, 1.2), CF(-2, 2.15, 2.6), orange)
    end,
    beats = {
      { V(4.6, 0, -0.2), 0, "lift", 1.3 },
      { V(-1.8, 0, 0.9), 0, "hammer", 4, "carry" },
      { V(-2.6, 0, -1.6), -20, "listen", 1.6 },
    },
  },
  map = {
    color = rgb(74, 172, 92),
    build = function(add)
      for i, place in { V(4, 0, 1.6), V(0, 0, 3), V(-4, 0, 1.4) } do
        add(V(0.14, 3, 0.14), CF(place + V(0, 1.5, 0)), wood)
        add(V(1, 0.6, 0.08), CF(place + V(-0.5, 2.7, 0)), i == 2 and orange or green)
      end
    end,
    beats = {
      { V(4, 0, -0.4), 0, "survey", 2.4 },
      { V(0, 0, 1), 0, "lift", 1.4 },
      { V(-4, 0, -0.6), 0, "survey", 2.4 },
    },
  },
  gameplay = {
    color = rgb(228, 36, 44),
    build = function(add)
      add(V(3.6, 2.6, 1.6), CF(1.4, 1.3, 3), dark)
      for i, size in { 1.7, 1.1 } do
        add(V(0.2, size, size), CF(3 - i * 1.3, 1.6, 2.1) * face(90), i == 1 and red or steel, tube)
      end
      add(V(1.4, 1, 1), CF(-2.8, 0.5, 2.4), steel)
      add(V(0.16, 1.7, 0.16), CF(-2.8, 1.6, 2.4) * CFrame.Angles(0, 0, 0.4), ink)
      add(V(0.44, 0.44, 0.44), CF(-3.15, 2.4, 2.4), red, ball)
    end,
    beats = {
      { V(1.4, 0, 0.5), 0, "hammer", 3.4 },
      { V(-2.8, 0, 0.6), 0, "pull", 1.8 },
      { V(0, 0, -1.8), 0, "listen", 1.6 },
    },
  },
  ui = {
    color = rgb(120, 112, 255),
    build = function(add)
      add(V(6, 3.4, 0.16), CF(0, 3.6, 3), rgb(30, 32, 48))
      add(V(6, 0.4, 0.06), CF(0, 5.1, 2.88), rgb(120, 112, 255))
      add(V(1.4, 2.4, 0.06), CF(2.1, 3.5, 2.88), dark)
      for i = 0, 3 do
        add(
          V(1.6, 1, 0.06),
          CF(0.3 - i % 2 * 1.9, 4.2 - i // 2 * 1.3, 2.88),
          i == 2 and green or white
        )
      end
    end,
    beats = {
      { V(1.6, 0, 1), 0, "type", 2.8 },
      { V(-1.6, 0, 1), 0, "swipe", 2.6 },
      { V(0, 0, -2), 0, "listen", 1.6 },
    },
  },
  vfx = {
    color = rgb(150, 84, 255),
    build = function(add)
      add(V(0.8, 2.2, 2.2), CF(0, 0.4, 1.4) * flat, dark, tube)
      add(
        V(1, 1.6, 1),
        CF(0, 2.2, 1.4) * CFrame.Angles(0.6, 0.7, 0.3),
        rgb(64, 224, 255),
        nil,
        true
      )
    end,
    beats = {
      { V(2.8, 0, 0.6), -60, "conduct", 2.4 },
      { V(0, 0, -1.6), 0, "burst", 2 },
      { V(-2.8, 0, 0.6), 60, "conduct", 2.4 },
    },
  },
  sfx = {
    color = rgb(20, 176, 176),
    build = function(add)
      for _, x in { -3.4, 3.4 } do
        add(V(1.8, 3.6, 1.6), CF(x, 1.8, 2.8), ink)
        for i, size in { 1.3, 0.8 } do
          add(V(0.12, size, size), CF(x, 0.1 + i * 1.3, 1.96) * face(90), rgb(20, 176, 176), tube)
        end
      end
      add(V(3, 0.3, 1.3), CF(0, 2, 2.6), steel)
      add(V(0.4, 1.9, 0.6), CF(0, 0.95, 2.6), ink)
    end,
    beats = {
      { V(0, 0, 1), 0, "type", 2.8 },
      { V(3.2, 0, 0.4), 0, "listen", 1.8 },
      { V(-0.8, 0, -1.4), 0, "conduct", 2.8 },
    },
  },
  animation = {
    color = orange,
    build = function(add)
      for i, lean in { -0.5, 0, 0.5 } do
        local place = CF(4.4 - i * 2.2, 0, 2.8)
        add(V(0.3, 1.5, 1.5), place * CF(0, 0.15, 0) * flat, dark, tube)
        local body = place * CF(0, 1.2, 0) * CFrame.Angles(0, 0, lean)
        add(V(0.6, 1.4, 0.4), body, i == 2 and orange or steel)
        add(V(0.7, 0.7, 0.7), body * CF(0, 1.1, 0), i == 2 and orange or steel, ball)
      end
    end,
    beats = {
      { V(2.2, 0, 0.8), 0, "conduct", 2.4 },
      { V(0, 0, -1.4), 0, "dance", 2.6 },
      { V(-2.2, 0, 0.8), 0, "conduct", 2.4 },
    },
  },
  testing = {
    color = rgb(150, 214, 44),
    build = function(add)
      add(V(2.4, 4, 1.6), CF(1.4, 2, 3), rgb(30, 84, 60))
      add(V(1.8, 1.4, 0.08), CF(1.4, 3, 2.16), rgb(64, 224, 255), nil, true)
      for i = 1, 3 do
        add(V(1.4, i * 0.6, 1.4), CF(-0.6 - i * 1.4, i * 0.3, 2.6), rgb(150, 214, 44))
      end
    end,
    beats = {
      { V(1.4, 0, 0.8), 0, "play", 3.6 },
      { V(-3, 0, 0.8), 0, "hop", 2.2 },
      { V(-0.6, 0, -1.4), 0, "listen", 1.6 },
    },
  },
}

local crew = workspace:WaitForChild("CityRobots")
local scenery = Instance.new("Folder")
scenery.Name = "RobotPaths"
scenery.Parent = workspace

local function piece(parent, size, frame, color, shape, glow)
  local part = Instance.new("Part")
  part.Shape = shape or Enum.PartType.Block
  part.Size = size
  part.CFrame = frame
  part.Color = color
  part.Material = glow and Enum.Material.Neon or Enum.Material.SmoothPlastic
  part.Anchored = true
  part.CanCollide = false
  part.CanQuery = false
  part.CanTouch = false
  part.CastShadow = not glow
  part.Parent = parent
  return part
end

local function scene(model, station)
  local folder = Instance.new("Folder")
  folder.Name = model.Name
  folder.Parent = scenery
  local base = crew:GetAttribute("Site") * CF(0, 0, (model:GetAttribute("Lane") - 1) * spacing)
  local pads, lines = {}, {}
  for i = 1, station.short and 2 or #order do
    local name = order[i]
    local x = stops[name]
    piece(folder, V(0.1, 2.9, 2.9), base * CF(x, 0.05, 0) * flat, ink, tube)
    pads[i] = piece(folder, V(0.12, 2.3, 2.3), base * CF(x, 0.07, 0) * flat, dark, tube)
    if i > 1 then
      local before = stops[order[i - 1]]
      local length = before - x - 3.2
      lines[i] = piece(folder, V(length, 0.08, 0.4), base * CF((before + x) / 2, 0.05, 0), dark)
    end
  end
  station.build(function(size, offset, color, shape, glow)
    return piece(folder, size, base * CF(stops.work, 0, 0) * offset, color, shape, glow)
  end)
  local gate = base * CF(stops.check, 0, 0)
  local podium = base * CF(stops.review - 3, 0, 0)
  local scan
  if not station.short then
    for _, z in { -2, 2 } do
      piece(folder, V(0.4, 6.6, 0.4), gate * CF(0, 3.3, z), ink)
    end
    piece(folder, V(0.4, 0.4, 4.4), gate * CF(0, 6.6, 0), ink)
    scan = piece(folder, V(0.1, 0.12, 3.6), gate * CF(0, 1, 0), dark, nil, true)
    piece(folder, V(1.4, 2.2, 2.2), podium * CF(0, 0.7, 0) * flat, ink, tube)
  end
  local result = piece(folder, V(1.1, 1.1, 1.1), podium * CF(0, 2.2, 0), station.color, nil, true)
  result.Transparency = 1
  local spark = Instance.new("ParticleEmitter")
  spark.Color = ColorSequence.new(station.color)
  spark.Size = NumberSequence.new(0.24, 0)
  spark.Lifetime = NumberRange.new(0.4, 0.8)
  spark.Speed = NumberRange.new(3, 6)
  spark.SpreadAngle = Vector2.new(60, 60)
  spark.LightEmission = 0.7
  spark.Rate = 16
  spark.Enabled = false
  local source = piece(folder, V(0.2, 0.2, 0.2), base * CF(stops.work, 2.6, 2.2), station.color)
  source.Transparency = 1
  spark.Parent = source
  return {
    folder = folder,
    base = base,
    pads = pads,
    lines = lines,
    scan = scan,
    gate = gate,
    result = result,
    rest = podium * CF(0, 2.2, 0),
    spark = spark,
    retries = {},
  }
end

local function opening()
  local hatch = piece(scenery, V(0.1, 4.4, 4.4), CF(0, -40, 0), dark, tube)
  local dust = Instance.new("ParticleEmitter")
  dust.Color = ColorSequence.new(rgb(196, 200, 208))
  dust.Size = NumberSequence.new(0.5, 0)
  dust.Lifetime = NumberRange.new(0.3, 0.7)
  dust.Speed = NumberRange.new(4, 8)
  dust.SpreadAngle = Vector2.new(70, 70)
  dust.EmissionDirection = Enum.NormalId.Right
  dust.Rate = 40
  dust.Enabled = not crew:GetAttribute("Calm")
  dust.Parent = hatch
  return hatch, dust
end

local function badge(model)
  local gui = Instance.new("BillboardGui")
  gui.Name = "RobotLabel"
  gui.Adornee = model:WaitForChild("Head")
  gui.Size = UDim2.fromOffset(136, 28)
  gui.StudsOffsetWorldSpace = V(0, 2.7, 0)
  gui.AlwaysOnTop = true
  local text = Instance.new("TextLabel")
  text.Size = UDim2.fromScale(1, 1)
  text.BackgroundColor3 = rgb(38, 46, 78)
  text.BackgroundTransparency = 0.2
  text.TextColor3 = white
  text.FontFace = Font.fromEnum(Enum.Font.BuilderSansMedium)
  text.TextSize = 15
  text.Parent = gui
  local corner = Instance.new("UICorner")
  corner.CornerRadius = UDim.new(1, 0)
  corner.Parent = text
  gui.Parent = model
  return gui, text
end

local reach = 12
local function beside(center, size, from)
  local character = players.LocalPlayer.Character
  local toward = character and (character:GetPivot().Position - center) * V(1, 0, 1)
  if not size or not toward or toward.Magnitude < 0.1 then
    return center
  end
  local ahead = toward.Unit
  local side = V(-ahead.Z, 0, ahead.X)
  if side:Dot(from - center) < 0 then
    side = -side
  end
  local function clear(way)
    return (math.abs(way.X) * size.X + math.abs(way.Z) * size.Z) / 2 + 2.5
  end
  local out = math.max(clear(side), 5)
  local place = center + side * math.min(out, reach)
  if out > reach then
    place += ahead * math.min(clear(ahead), toward.Magnitude)
  end
  return place, center + toward - place
end

local busy = {
  hammer = true,
  type = true,
  sketch = true,
  conduct = true,
  burst = true,
  swipe = true,
  pull = true,
}
local visits = 0
local function travel(model)
  local station = stations[model:GetAttribute("Role")]
  if not station then
    return
  end
  local root = model:WaitForChild("HumanoidRootPart")
  local height = model:WaitForChild("Humanoid").HipHeight + root.Size.Y / 2
  local set = scene(model, station)
  local label, words = badge(model)
  local at, yaw, sunk = V(stops.work, 0, 0), 0, depth
  local beat, clock, goal, step, attempt = 0, 0, nil, nil, 1
  local hold
  local alone = false

  local function pose(name)
    model:SetAttribute("Pose", name)
    set.spark.Enabled = step == "work" and busy[name] == true and not crew:GetAttribute("Calm")
  end
  local turned = 0
  local function show(dt)
    local held = model:GetAttribute("Pose")
    local carried = held == "carry" or held == "hold"
    local rested = not station.short and (step == "done" or step == "review")
    set.result.Transparency = (carried or rested) and 0 or 1
    if carried then
      set.result.CFrame = root.CFrame * CF(0, 0.5, -1.7)
    elseif rested then
      turned += crew:GetAttribute("Calm") and 0 or 60 * dt
      set.result.CFrame = set.rest * face(turned)
    end
  end
  local function stand()
    root.CFrame = set.base * CF(at + V(0, height - sunk, 0)) * face(yaw)
  end
  local function light()
    if step == "home" then
      return
    end
    local far = reached[step]
    for i, pad in set.pads do
      local current = i == far
      local color = i < far and green or current and now or dark
      if current and step == "asks" then
        color = orange
      elseif current and step == "stuck" then
        color = red
      elseif step == "done" or step == "review" then
        color = green
      end
      pad.Color = color
      pad.Material = i <= far and Enum.Material.Neon or Enum.Material.SmoothPlastic
      if set.lines[i] then
        set.lines[i].Color = i <= far and green or dark
        set.lines[i].Material = pad.Material
      end
    end
    if set.scan then
      set.scan.Color = step == "check" and green or dark
    end
    for i = #set.retries + 1, math.min(attempt - 1, 3) do
      local place = set.base * CF(stops.work + 1.6 - i * 0.8, 6.6, 3)
      set.retries[i] = piece(set.folder, V(0.5, 0.5, 0.5), place, orange, ball, true)
    end
  end
  local function aim()
    if step == "work" then
      beat = crew:GetAttribute("Calm") and 1 or beat % #station.beats + 1
      local spot = station.beats[beat]
      goal = V(stops.work, 0, 0) + spot[1]
      hold = { yaw = spot[2] + 180, pose = spot[3], time = spot[4], walk = spot[5] }
    elseif step == "greet" then
      beat += 1
      goal = V(stops.work, 0, -2.6)
      hold =
        { yaw = 0, pose = beat == 1 and "wave" or "listen", time = beat == 1 and 2, walk = "idle" }
    elseif step == "review" then
      local center = model:GetAttribute("Center")
      local rest = station.short and V(stops.work, 0, -2.6) or V(stops.review, 0, 0)
      goal = rest
      hold = { yaw = 0, pose = "idle" }
      if center then
        local place, toward =
          beside(center, model:GetAttribute("Size"), set.base:PointToWorldSpace(at))
        goal = set.base:PointToObjectSpace(place)
        if toward then
          local ahead = set.base:VectorToObjectSpace(toward)
          hold.yaw = math.deg(math.atan2(-ahead.X, -ahead.Z))
        end
      end
    elseif step == "asks" then
      goal, hold = V(stops.work, 0, -2.6), { yaw = 0, pose = "wave" }
    elseif step == "stuck" then
      goal, hold = V(stops.work, 0, -2.6), { yaw = 0, pose = "slump" }
    elseif step == "done" then
      goal = alone and at or V(stops.review, 0, 0)
      hold = { yaw = alone and yaw or 0, pose = "dance", walk = "carry" }
    elseif step == "home" then
      local exit = station.short and stops.queue + 7 or stops.review - 14
      goal, hold = V(exit, 0, 0), { yaw = 90, pose = "idle" }
    else
      goal, hold = V(stops.check, 0, 0), { yaw = 90, pose = "hold", walk = "carry" }
    end
    clock = 0
  end
  local function change()
    local fresh = model:GetAttribute("Step")
    local tries = model:GetAttribute("Attempt") or 1
    if fresh == step and tries == attempt then
      return
    end
    step, attempt, beat = fresh, tries, 0
    alone = step == "review" or alone and (step == "done" or step == "home")
    set.folder.Parent = if alone then nil else scenery
    label.Enabled = step == "work" or labels[step] ~= nil
    local again = step == "work" and attempt > 1
    words.Text = labels[step] or again and "Repairing" or "Working"
    words.TextColor3 = again and repair or tones[step] or white
    light()
    aim()
  end
  model:GetAttributeChangedSignal("Step"):Connect(change)
  model:GetAttributeChangedSignal("Attempt"):Connect(change)
  for _, name in { "Center", "Size" } do
    model:GetAttributeChangedSignal(name):Connect(function()
      if step == "review" then
        aim()
      end
    end)
  end
  change()
  at, yaw = goal, hold.yaw
  stand()
  local hatch, dust = opening()

  local head = model.Head
  local crown = V(0, head.Size.Y / 2 + 1.1, 0)
  local spot
  local function locate()
    local camera = workspace.CurrentCamera
    local view = camera.ViewportSize
    local top = camera:WorldToViewportPoint(head.Position + crown)
    local foot = camera:WorldToViewportPoint(root.Position - V(0, height, 0))
    local found
    if top.Z > 0 then
      found = string.format("%.0f %.0f %.0f", top.X, top.Y, math.max(foot.Y - top.Y, 0))
    else
      found = string.format("%.0f %.0f 0", top.X < view.X / 2 and view.X or 0, view.Y * 0.4)
    end
    if found ~= spot then
      spot = found
      print("CITY_ROBOT " .. model.Name .. " " .. found)
    end
  end
  visits += 1
  local after = "Robot" .. visits
  frames:BindToRenderStep(after, Enum.RenderPriority.Last.Value, locate)

  local connection
  connection = frames.PreRender:Connect(function(dt)
    if not model.Parent then
      connection:Disconnect()
      frames:UnbindFromRenderStep(after)
      if not crew:FindFirstChild(model.Name) then
        print("CITY_ROBOT " .. model.Name .. " away")
      end
      set.folder:Destroy()
      hatch:Destroy()
      return
    end
    dt = math.min(dt, 0.1)
    local calm = crew:GetAttribute("Calm")
    if sunk > depth - 0.5 and step ~= "home" then
      at, yaw = goal, hold.yaw
      hatch.CFrame = set.base * CF(at + V(0, 0.1, 0)) * flat
    end
    local way = goal - at
    if sunk > 0 then
      sunk = calm and 0 or math.max(sunk - math.max(3, sunk * 3) * dt, 0)
      pose("wave")
      if sunk == 0 then
        dust.Enabled = false
        hatch.Transparency = 1
        debris:AddItem(hatch, 1)
      end
    elseif way.Magnitude > 0.05 then
      local pace = math.max(speed, way.Magnitude / 2)
      local move = calm and way.Magnitude or math.min(way.Magnitude, pace * dt)
      at += way.Unit * move
      yaw = math.deg(math.atan2(-way.X, -way.Z))
      pose(hold.walk or "walk")
    else
      yaw = hold.yaw
      pose(hold.pose)
      clock += dt
      if hold.time and clock >= hold.time and not calm then
        aim()
      end
    end
    if step == "check" and set.scan then
      local swing = calm and 0.5 or 0.5 + 0.5 * math.sin(os.clock() * 3)
      set.scan.CFrame = set.gate * CF(0, 0.6 + swing * 5.4, 0)
    end
    stand()
    show(dt)
  end)
end
local function join(model)
  if model:GetAttribute("Step") and crew:GetAttribute("Site") then
    travel(model)
  end
end
crew.ChildAdded:Connect(join)
for _, model in crew:GetChildren() do
  task.spawn(join, model)
end
