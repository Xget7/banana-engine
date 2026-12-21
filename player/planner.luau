-- Session builds start only on an explicit command. The server owns sites and review.
local player = game:GetService("Players"):GetPlayers()[1]
local http = game:GetService("HttpService")
local commands = Instance.new("BindableEvent")
commands.Name = "CityPlanner"
commands.Parent = game:GetService("ServerStorage")
local V, CF, rgb = Vector3.new, CFrame.new, Color3.fromRGB
local ink, cyan = rgb(30, 39, 57), rgb(115, 248, 255)
local gold, wood = rgb(255, 173, 48), rgb(178, 104, 55)
local jobs, running, serial, paused = {}, {}, 0, false
local function send(data)
  print("CITY_PLAN " .. http:JSONEncode(data))
end
local function folder(name)
  local m = Instance.new("Model")
  m.Name = name
  m.Parent = workspace
  return m
end
local function block(parent, name, size, frame, color, glow)
  local part = Instance.new("Part")
  part.Name = name
  part.Anchored = true
  part.CanCollide = false
  part.CanQuery = false
  part.CanTouch = false
  part.Color = color
  part.Size = size
  part.Material = glow and Enum.Material.Neon or Enum.Material.SmoothPlastic
  part.CFrame = frame
  part.Parent = parent
  return part
end

local recipes = {}
function recipes.lights(step, make, preview)
  if step == 1 then
    make("Foot", 0, 0.14, 0, 1.45, 0.28, 1.45, ink)
  elseif step == 2 then
    make("Post", 0, 2.9, 0, 0.38, 5.4, 0.38, ink)
  elseif step == 3 then
    make("Collar", 0, 5.4, 0, 0.66, 0.42, 0.66, gold)
    make("Crossbar", 0, 5.75, 0, 3.6, 0.28, 0.86, ink)
  else
    for _, s in { -1, 1 } do
      local bulb = make("Lamp", s * 1.27, 5.51, 0, 0.91, 0.28, 0.76, rgb(255, 233, 149), true)
      if preview then
        continue
      end
      local light = Instance.new("PointLight")
      light.Color = bulb.Color
      light.Range = 14
      light.Brightness = 2.5
      light.Parent = bulb
    end
  end
end
function recipes.bench(step, make)
  if step == 1 then
    for _, s in { -1, 1 } do
      make("Leg", s * 1.9, 0.65, 0, 0.35, 1.3, 1.8, ink)
    end
  elseif step == 2 then
    for i = -1, 1 do
      make("Seat", 0, 1.36, i * 0.64, 5.1, 0.21, 0.57, wood)
    end
  elseif step == 3 then
    for _, s in { -1, 1 } do
      make("Brace", s * 1.9, 2, -0.91, 0.29, 1.85, 0.28, ink)
    end
  else
    for i = 0, 1 do
      make("Back", 0, 2.09 + i * 0.59, -0.72, 5.1, 0.52, 0.2, wood)
    end
  end
end
function recipes.tree(step, make)
  if step == 1 then
    make("Planter", 0, 0.48, 0, 3.1, 0.96, 3.1, rgb(184, 94, 65))
  elseif step == 2 then
    make("Rim", 0, 0.95, 0, 3.32, 0.25, 3.32, rgb(241, 164, 112))
    make("Trunk", 0, 2.4, 0, 0.77, 3, 0.77, wood)
  elseif step == 3 then
    make("Leaves", 0, 4.32, 0, 4.35, 2.7, 3.9, rgb(48, 159, 104))
  else
    make("Crown", 0.35, 5.92, 0, 3, 1.78, 2.8, rgb(119, 203, 103))
    make("Branch", -1.76, 4.99, 0.32, 1.61, 1.49, 2.05, rgb(82, 189, 101))
  end
end
function recipes.path(step, make)
  local z = 5 - step * 2
  make("Tile", 0, 0.09, z, 4, 0.18, 1.85, rgb(103, 119, 140))
  for _, s in { -1, 1 } do
    make("Strip", s * 1.83, 0.19, z, 0.12, 0.06, 1.71, cyan, true)
  end
end
local function report(j)
  local position = j.site.Position
  send({
    id = j.id,
    quest = j.quest,
    turn = j.turn,
    slot = j.slot,
    target = j.target,
    kind = j.kind,
    site = { position.X, position.Y, position.Z },
    status = j.status,
    step = j.step,
    paused = j.paused,
    checked = j.checked,
  })
end
-- Use the same dimensions as the final parts, with no queries, collisions or light sources.
local tweens = game:GetService("TweenService")
local function ease(part, duration, goal, delay)
  local info =
    TweenInfo.new(duration, Enum.EasingStyle.Quad, Enum.EasingDirection.Out, 0, false, delay or 0)
  tweens:Create(part, info, goal):Play()
end
local function blueprint(j)
  j.preview = folder("Blueprint" .. j.id)
  j.layers = {}
  for step = 1, 4 do
    local layer = Instance.new("Folder")
    layer.Name = "Step" .. step
    layer.Parent = j.preview
    j.layers[step] = layer
    recipes[j.kind](step, function(name, x, y, z, w, h, d)
      local ghost = block(layer, name, V(w, h, d), j.site * CF(x, y, z), rgb(14, 136, 237), false)
      ghost.Transparency = 1
      ease(ghost, 0.26, { Transparency = 0.74 }, (step - 1) * 0.07)
      ghost.CastShadow = false
      local outline = Instance.new("SelectionBox")
      outline.Adornee = ghost
      outline.Color3 = rgb(47, 211, 255)
      outline.LineThickness = 0.025
      outline.SurfaceTransparency = 1
      outline.Transparency = 1
      outline.Parent = ghost
      ease(outline, 0.23, { Transparency = 0 }, (step - 1) * 0.07)
      return ghost
    end, true)
  end
end
local settleTime = 0.28
local function advance(j)
  j.step += 1
  j.layers[j.step]:Destroy()
  recipes[j.kind](j.step, function(name, x, y, z, w, h, d, color, glow)
    local final = j.site * CF(x, y, z)
    local part = block(j.model, name, V(w, h, d), final * CF(0, 0.36, 0), color, glow)
    part.Transparency = 0.65
    ease(part, settleTime, { CFrame = final, Transparency = 0 })
    return part
  end)
  if j.step == 4 then
    running[j.id] = nil
    j.preview:Destroy()
    j.preview = nil
    j.layers = nil
    -- A ticket can be tested immediately on entering review. Wait for the
    -- final parts to reach their recipe coordinates before offering review.
    task.delay(settleTime, function()
      if jobs[j.id] ~= j then
        return
      end
      j.status = "review"
      report(j)
    end)
    return
  end
  report(j)
end
local function siteFor(side)
  local root = player.Character and player.Character:FindFirstChild("HumanoidRootPart")
  if not root then
    return
  end
  local dir = root.CFrame.LookVector * V(1, 0, 1)
  if dir.Magnitude < 0.1 then
    dir = V(0, 0, -1)
  end
  local forward = dir.Unit
  local right = V(-forward.Z, 0, forward.X)
  for n = 0, 5 do
    local pos = root.Position + forward * (10 + n * 9) + right * (5 * side)
    local hit = workspace:Raycast(pos + V(0, 3, 0), V(0, -16, 0))
    if not hit then
      continue
    end
    local point = V(pos.X, hit.Position.Y, pos.Z)
    local clear = true
    for _, j in jobs do
      if (j.site.Position - point).Magnitude < 8 then
        clear = false
        break
      end
    end
    if clear then
      return CFrame.lookAt(point, point + forward)
    end
  end
end
local function build(kind, site, quest, old, turn, slot, target)
  if old then
    old.model:Destroy()
    jobs[old.id] = nil
    old.status = "removed"
    report(old)
  end
  serial += 1
  local j = {
    quest = quest,
    turn = old and old.turn or turn,
    slot = old and old.slot or slot,
    target = old and old.target or target,
    id = serial,
    kind = kind,
    site = site,
    model = folder("LocalBuild" .. serial),
    step = 0,
    elapsed = 0,
    status = "building",
    paused = false,
  }
  blueprint(j)
  jobs[serial] = j
  running[serial] = j
  report(j)
end
-- Pin sites are selected by the client camera, then checked against the server world.
local pins = {}
local function clearPins()
  for _, pin in pins do
    pin.marker:Destroy()
  end
  table.clear(pins)
  send({ pins = 0 })
end
local function pinSite(value)
  local x, y, z = value:match("^([%d%.%-]+) ([%d%.%-]+) ([%d%.%-]+)$")
  x, y, z = tonumber(x), tonumber(y), tonumber(z)
  if not x or not y or not z or math.max(math.abs(x), math.abs(y), math.abs(z)) > 1000000 then
    return send({ error = "Invalid point." })
  end
  local hit = workspace:Raycast(V(x, y + 0.5, z), V(0, -1, 0))
  if not hit or hit.Normal.Y < 0.85 then
    return send({ error = "Pick a flat surface." })
  end
  local point = hit.Position
  if #pins >= 2 then
    return send({ error = "Two sites selected. Clear them to start over." })
  end
  for _, list in { jobs, pins } do
    for _, entry in list do
      if (entry.site.Position - point).Magnitude < 8 then
        return send({ error = "Leave 8 studs between builds." })
      end
    end
  end
  local site = CF(point)
  local n = #pins + 1
  local marker = folder("BuildPoint" .. n)
  local color = n == 1 and cyan or gold
  for _, s in { -1, 1 } do
    block(marker, "Edge", V(2.5, 0.08, 0.1), site * CF(0, 0.08, s * 1.2), color, true)
    block(marker, "Edge", V(0.1, 0.08, 2.5), site * CF(s * 1.2, 0.08, 0), color, true)
  end
  local post = block(marker, "Pin", V(0.1, 1.8, 0.1), site * CF(0, 0.94, 0), color, true)
  local gui = Instance.new("BillboardGui")
  gui.Size = UDim2.fromOffset(28, 28)
  gui.StudsOffsetWorldSpace = V(0, 1.2, 0)
  gui.AlwaysOnTop = true
  local number = Instance.new("TextLabel")
  number.Size = UDim2.fromScale(1, 1)
  number.Text = tostring(n)
  number.TextSize = 16
  number.TextColor3 = ink
  number.BackgroundColor3 = color
  number.BorderSizePixel = 0
  local circle = Instance.new("UICorner")
  circle.CornerRadius = UDim.new(0.5, 0)
  circle.Parent = number
  number.Parent = gui
  gui.Parent = post
  pins[n] = { site = site, marker = marker, target = hit.Instance.Name }
  send({ pins = n })
end
-- Resolve the entire command before placing either model.
local function start(value, pinned, quest, turn)
  local function reject(message)
    send({ error = message, turn = turn })
  end
  local kinds = string.split(value, ",")
  if #kinds > 2 or (quest and #kinds ~= 1) then
    return reject("Choose one or two builds.")
  end
  if pinned and #kinds ~= #pins then
    return reject("Select one point per build.")
  end
  local active = 0
  for _, j in jobs do
    if quest and j.quest == quest then
      return reject("This quest already has a build.")
    end
    if j.status ~= "kept" then
      active += 1
    end
  end
  if active + #kinds > 2 then
    return reject("Finish a build first.")
  end
  local sites = {}
  for i, kind in kinds do
    if not recipes[kind] then
      return reject("Unknown build.")
    end
    local site = pinned and pins[i].site or siteFor(i + active == 1 and -1 or 1)
    if not site then
      return reject("Move to open ground and try again.")
    end
    sites[i] = site
  end
  for i, kind in kinds do
    build(kind, sites[i], quest, nil, turn, turn and i, pinned and pins[i].target or nil)
  end
  if pinned then
    clearPins()
  end
end
commands.Event:Connect(function(op, value, turn)
  if op == "pin" then
    pinSite(value)
  elseif op == "clearPins" then
    clearPins()
  elseif op == "buildAtPins" or op == "build" then
    start(value, op == "buildAtPins", nil, turn)
  elseif op == "quest" then
    local kind, quest = value:match("^(%a+) (CV%-%d+)$")
    if not quest then
      return send({ error = "Choose a quest and a build." })
    end
    start(kind, false, quest)
  elseif op == "pauseAll" or op == "resumeAll" then
    paused = op == "pauseAll"
    send({ paused = paused })
  else
    local id, kind = value:match("^(%d+) ?(%a*)$")
    local j = jobs[tonumber(id)]
    if not j then
      return send({ error = "This build is no longer available." })
    end
    if op == "remove" then
      if j.preview then
        j.preview:Destroy()
      end
      j.model:Destroy()
      jobs[j.id] = nil
      running[j.id] = nil
      j.status = "removed"
    elseif op == "test" and j.status == "review" then
      local parts = j.model:GetChildren()
      local seen, expected = 0, 0
      for step = 1, 4 do
        recipes[j.kind](step, function(name, x, y, z, w, h, d)
          expected += 1
          for i, part in parts do
            if
              part.Name == name
              and (part.Size - V(w, h, d)).Magnitude < 0.01
              and (part.Position - (j.site * CF(x, y, z)).Position).Magnitude < 0.05
            then
              table.remove(parts, i)
              seen += 1
              break
            end
          end
        end, true)
      end
      j.checked = seen == expected and #parts == 0
    elseif op == "accept" and j.status == "review" then
      j.status = "kept"
    elseif op == "edit" and j.status == "review" then
      if not recipes[kind] then
        return send({ error = "Unknown build." })
      end
      return build(kind, j.site, j.quest, j)
    elseif (op == "pause" or op == "resume") and j.status == "building" then
      j.paused = op == "pause"
    else
      return send({ error = "This build has already changed." })
    end
    report(j)
  end
end)
send({ ready = true, paused = false })
game:GetService("RunService").Heartbeat:Connect(function(dt)
  if paused then
    return
  end
  for _, j in running do
    if not j.paused then
      j.elapsed += dt
      if j.elapsed >= 1.65 then
        j.elapsed -= 1.65
        advance(j)
      end
    end
  end
end)
