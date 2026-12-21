-- Session builds start only on an explicit command. The server owns sites and review.
local player = game:GetService("Players"):GetPlayers()[1]
local http = game:GetService("HttpService")
local commands = Instance.new("BindableEvent")
commands.Name = "CityPlanner"
commands.Parent = game:GetService("ServerStorage")
local card = Instance.new("StringValue")
card.Name = "CityWorkerCard"
card.Value = ""
card.Parent = game:GetService("ReplicatedStorage")
local shownWorker, cardSerial = nil, 0
local function hideCard()
  shownWorker = nil
  card.Value = ""
end
local function showCard(item, turn, slot, count, point)
  if not item.worker or item.worker.model.Parent ~= workspace then
    return
  end
  shownWorker = item.worker
  cardSerial += 1
  card.Value = http:JSONEncode({
    serial = cardSerial,
    model = shownWorker.model.Name,
    kind = item.kind,
    turn = turn,
    slot = slot,
    count = count,
    point = point,
    credits = 0,
    id = item.id or 0,
    duration = item.duration,
    checked = item.checked,
  })
end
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
  local top = j.worker and j.worker.top
  send({
    id = j.id,
    quest = j.quest,
    turn = j.turn,
    slot = j.slot,
    target = j.target,
    kind = j.kind,
    site = { position.X, position.Y, position.Z },
    anchor = top and { top.X, top.Y, top.Z },
    duration = j.duration,
    status = j.status,
    step = j.step,
    paused = j.paused,
    checked = j.checked,
  })
end
local function verify(j)
  local parts = j.model:GetChildren()
  local seen, expected = 0, 0
  for step = 1, 4 do
    recipes[j.kind](step, function(name, x, y, z, w, h, d)
      expected += 1
      for i, part in parts do
        if
          part.Name == name
          and part:IsA("BasePart")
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
  return seen == expected and #parts == 0
end
-- Use the same dimensions as the final parts, with no queries, collisions or light sources.
local tweens = game:GetService("TweenService")
local function ease(part, duration, goal, delay)
  local info =
    TweenInfo.new(duration, Enum.EasingStyle.Quad, Enum.EasingDirection.Out, 0, false, delay or 0)
  tweens:Create(part, info, goal):Play()
end
local yellow, shell, steel = rgb(255, 213, 24), rgb(246, 247, 235), rgb(85, 106, 130)
local function builder(turn, slot, frame, site)
  local model = folder("Builder" .. turn .. "_" .. slot)
  local function piece(name, x, y, z, w, h, d, color, glow)
    return block(model, name, V(w, h, d), frame * CF(x, y, z), color, glow)
  end
  local hand = frame.RightVector:Dot(site.Position - frame.Position) > 0 and 1 or -1
  piece("Chassis", 0, 1.01, 0, 1.14, 1, 0.84, ink)
  piece("Vest", 0, 1.16, 0, 1.26, 0.72, 0.93, gold)
  piece("Reflector", 0, 1.01, 0, 1.28, 0.13, 0.95, shell)
  piece("Head", 0, 2.12, 0, 1.88, 1.1, 1.3, shell)
  piece("Visor", 0, 2.14, -0.67, 1.64, 0.8, 0.16, ink)
  piece("Brim", 0, 2.73, -0.12, 2.18, 0.16, 1.77, yellow)
  piece("Helmet", 0, 2.94, 0, 1.91, 0.34, 1.48, yellow)
  local crest = piece("Crest", 0, 3.09, 0, 0.38, 0.22, 1.5, yellow)
  for _, s in { -1, 1 } do
    piece("Boot", s * 0.39, 0.2, -0.1, 0.63, 0.4, 0.94, ink)
    piece("Shin", s * 0.39, 0.46, 0, 0.43, 0.28, 0.55, steel)
    piece("Shoulder", s * 0.89, 1.31, 0, 0.48, 0.49, 0.65, shell)
    piece("Ear", s, 2.1, 0, 0.2, 0.52, 0.52, gold)
    piece("Eye", s * 0.36, 2.16, -0.76, 0.19, 0.37, 0.06, cyan, true)
  end
  piece("Arm", -hand * 0.93, 0.94, 0, 0.31, 0.55, 0.41, steel)
  piece("Glove", -hand * 0.93, 0.7, -0.06, 0.48, 0.41, 0.54, ink)
  local wrist = frame * CF(hand * 0.99, 1.32, 0)
  local hammer = {
    piece("Arm", hand * 0.99, 1.26, -0.41, 0.32, 0.36, 0.64, steel),
    piece("Glove", hand * 0.99, 1.26, -0.8, 0.47, 0.46, 0.47, ink),
    piece("Grip", hand * 0.99, 1.46, -0.82, 0.16, 0.99, 0.16, wood),
    piece("Hammer", hand * 0.99, 2, -0.91, 0.36, 0.32, 0.69, steel),
    piece("HammerFace", hand * 0.99, 2, -1.29, 0.38, 0.34, 0.1, yellow),
  }
  local function strike()
    local swing = wrist * CFrame.Angles(-0.84, 0, 0)
    local info = TweenInfo.new(0.16, Enum.EasingStyle.Quad, Enum.EasingDirection.In, 0, true)
    for _, part in hammer do
      local target = swing * wrist:ToObjectSpace(part.CFrame)
      tweens:Create(part, info, { CFrame = target }):Play()
    end
  end
  return { model = model, top = crest.Position + V(0, crest.Size.Y / 2, 0), strike = strike }
end
local function releaseWorker(item)
  if item.worker then
    if shownWorker == item.worker then
      hideCard()
    end
    item.worker.model:Destroy()
    item.worker = nil
  end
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
  if j.worker then
    j.worker.strike()
  end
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
      if j.worker then
        j.worker.model:SetAttribute("Building", false)
        j.duration = time() - j.started
        j.checked = verify(j)
      end
      j.status = "review"
      report(j)
    end)
    return
  end
  report(j)
end
local function separated(point, entries, distance)
  for _, entry in entries do
    if
      (entry.site.Position - point).Magnitude < distance
      or (entry.worker and (entry.frame.Position - point).Magnitude < 4.5)
    then
      return false
    end
  end
  return true
end
local function clearAbove(frame, floor, size)
  local center = frame * CF(0, size.Y / 2 + 0.05, 0)
  for _, part in workspace:GetPartBoundsInBox(center, size) do
    if part ~= floor and part.CanCollide then
      return false
    end
  end
  return true
end
local function surfaceAt(point)
  local hit = workspace:Raycast(point + V(0, 0.5, 0), V(0, -1, 0))
  if hit and hit.Normal.Y >= 0.85 then
    return hit
  end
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
    if not hit or hit.Normal.Y < 0.85 then
      continue
    end
    local point = V(pos.X, hit.Position.Y, pos.Z)
    if separated(point, jobs, 8) then
      return { site = CFrame.lookAt(point, point + forward), floor = hit.Instance }
    end
  end
end
local function standFor(item, items)
  local root = player.Character and player.Character:FindFirstChild("HumanoidRootPart")
  if not root then
    return
  end
  local site = item.site
  local side = (site.Position - root.Position):Dot(site.RightVector) < 0 and -1 or 1
  for _, x in { side, -side } do
    local pos = site.Position + site.RightVector * (4.7 * x)
    local hit = workspace:Raycast(pos + V(0, 1.5, 0), V(0, -3, 0))
    if not hit or hit.Normal.Y < 0.85 then
      continue
    end
    local point = hit.Position
    local toward = (root.Position - point) * V(1, 0, 1)
    if
      toward.Magnitude < 3.5
      or not separated(point, jobs, 4.5)
      or not separated(point, items, 4.5)
    then
      continue
    end
    local direction = toward.Unit - site.RightVector * (x * 0.35)
    local frame = CFrame.lookAt(point, point + direction)
    local clear = clearAbove(frame, hit.Instance, V(2.4, 3.2, 2.5))
    for _, other in items do
      if other.frame and (other.frame.Position - point).Magnitude < 3.6 then
        clear = false
      end
    end
    if clear then
      return frame
    end
  end
end
local function build(item, quest, old, turn, slot)
  if old then
    item.worker = old.worker
    old.worker = nil
    old.model:Destroy()
    jobs[old.id] = nil
    old.status = "removed"
    report(old)
  end
  if item.worker then
    item.worker.model:SetAttribute("Building", true)
  end
  if shownWorker and shownWorker == item.worker then
    hideCard()
  end
  serial += 1
  local j = {
    quest = quest,
    turn = old and old.turn or turn,
    slot = old and old.slot or slot,
    target = item.target,
    id = serial,
    kind = item.kind,
    site = item.site,
    frame = item.frame,
    worker = item.worker,
    started = item.worker and time(),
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
local pending, lastProposal = nil, 0
local function dismiss()
  if pending then
    for _, item in pending.items do
      releaseWorker(item)
    end
    pending = nil
  end
end
local function clearPins()
  dismiss()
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
  local selected = V(x, y, z)
  local hit = surfaceAt(selected)
  if not hit or (hit.Position - selected).Magnitude >= 0.05 then
    return send({ error = "Pick a flat surface." })
  end
  local point = hit.Position
  if #pins >= 2 then
    return send({ error = "Two sites selected. Clear them to start over." })
  end
  if not separated(point, jobs, 8) or not separated(point, pins, 8) then
    return send({ error = "Leave 8 studs between builds." })
  end
  dismiss()
  local site = CF(point)
  local n = #pins + 1
  local marker = folder("BuildPoint" .. n)
  local white = rgb(255, 255, 255)
  local disk = CFrame.fromMatrix(point, hit.Normal, Vector3.zAxis:Cross(hit.Normal).Unit)
  local foot = block(marker, "Target", V(0.03, 0.78, 0.78), disk * CF(0.025, 0, 0), white, true)
  foot.Shape = Enum.PartType.Cylinder
  local post = block(marker, "Pin", V(0.07, 1.45, 0.07), site * CF(0, 0.75, 0), white, true)
  local gui = Instance.new("BillboardGui")
  gui.Size = UDim2.fromOffset(23, 23)
  gui.StudsOffsetWorldSpace = V(0, 0.8, 0)
  gui.AlwaysOnTop = true
  local number = Instance.new("TextLabel")
  number.Size = UDim2.fromScale(1, 1)
  number.Text = tostring(n)
  number.Font = Enum.Font.BuilderSansBold
  number.TextSize = 13
  number.TextColor3 = white
  number.BackgroundColor3 = rgb(37, 38, 42)
  number.BorderSizePixel = 0
  local circle = Instance.new("UICorner")
  circle.CornerRadius = UDim.new(0.5, 0)
  circle.Parent = number
  number.Parent = gui
  gui.Parent = post
  pins[n] = { site = site, marker = marker, target = hit.Instance.Name, floor = hit.Instance }
  send({ pins = n })
end
-- Resolve the entire command before placing either model.
local volumes = {
  bench = V(5.1, 2.95, 2),
  lights = V(3.6, 5.9, 1.45),
  tree = V(5.14, 6.81, 3.9),
  path = V(4, 0.23, 7.85),
}
local function available(item)
  local point = item.site.Position
  local surface = surfaceAt(point)
  return surface
    and surface.Instance == item.floor
    and (surface.Position - point).Magnitude < 0.05
    and separated(point, jobs, 8)
    and clearAbove(item.site, item.floor, volumes[item.kind])
end
local function start(value, pinned, quest, turn, propose)
  if propose or turn ~= nil then
    if type(turn) ~= "number" or turn < 1 or turn > 9007199254740991 or turn % 1 ~= 0 then
      return send({ error = "Invalid proposal." })
    end
  end
  local approved
  if propose then
    if turn <= lastProposal then
      return send({ error = "This plan has expired.", turn = turn })
    end
    lastProposal = turn
    dismiss()
  elseif turn then
    if
      not pending
      or pending.turn ~= turn
      or pending.pinned ~= pinned
      or pending.value ~= value
    then
      return send({ error = "This plan has changed.", turn = turn })
    end
    approved = pending
  elseif pending and not quest then
    return send({ error = "A plan is awaiting approval." })
  end
  local function reject(message)
    if approved then
      dismiss()
    end
    send({ error = message, turn = turn })
  end
  if type(value) ~= "string" then
    return reject("Unknown build.")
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
  local items = {}
  for i, kind in kinds do
    if not recipes[kind] then
      return reject("Unknown build.")
    end
    local item
    if approved then
      item = approved.items[i]
    elseif pinned then
      local pin = pins[i]
      item = { site = pin.site, floor = pin.floor, target = pin.target }
    else
      item = siteFor(i + active == 1 and -1 or 1)
    end
    if not item then
      return reject("Move to open ground and try again.")
    end
    item.kind = kind
    if (turn or pinned) and not available(item) then
      return reject("This site is no longer clear.")
    end
    items[i] = item
  end
  if propose then
    for _, item in items do
      item.frame = standFor(item, items)
      if not item.frame then
        return reject("No room for a builder next to this site.")
      end
    end
    local anchors = {}
    for i, item in items do
      item.worker = builder(turn, i, item.frame, item.site)
      local top = item.worker.top
      anchors[i] = { top.X, top.Y, top.Z }
    end
    pending = { turn = turn, pinned = pinned, value = value, items = items }
    return send({ proposal = turn, anchors = anchors })
  end
  if approved then
    pending = nil
  end
  for i, item in items do
    build(item, quest, nil, turn, turn and i)
  end
  if pinned then
    clearPins()
  end
end
commands.Event:Connect(function(op, value, turn)
  if op == "hideCard" then
    hideCard()
  elseif op == "showPlan" then
    local slot = turn
    if pending and value == tostring(pending.turn) and (slot == 1 or slot == 2) then
      local item = pending.items[slot]
      if item then
        showCard(item, pending.turn, slot, #pending.items, pending.pinned and slot or 0)
      end
    end
  elseif op == "showResult" then
    local j = type(value) == "string" and jobs[tonumber(value)]
    if j and value == tostring(j.id) and j.status == "review" then
      showCard(j, j.turn, j.slot, 1, 0)
    end
  elseif op == "pin" then
    pinSite(value)
  elseif op == "clearPins" then
    clearPins()
  elseif op == "propose" or op == "proposeAtPins" then
    start(value, op == "proposeAtPins", nil, turn, true)
  elseif op == "dismissPlan" then
    if pending and pending.turn == turn then
      dismiss()
    end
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
      releaseWorker(j)
      if j.preview then
        j.preview:Destroy()
      end
      j.model:Destroy()
      jobs[j.id] = nil
      running[j.id] = nil
      j.status = "removed"
    elseif op == "test" and j.status == "review" then
      j.checked = verify(j)
    elseif op == "accept" and j.status == "review" then
      releaseWorker(j)
      j.status = "kept"
    elseif op == "edit" and j.status == "review" then
      if not recipes[kind] then
        return send({ error = "Unknown build." })
      end
      return build({ kind = kind, site = j.site, target = j.target, frame = j.frame }, j.quest, j)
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
