-- Session-only building crew. The server owns the sites, parts and review state.
local player = game:GetService("Players"):GetPlayers()[1]
local http = game:GetService("HttpService")
local commands = Instance.new("BindableEvent")
commands.Name = "CityPlanner"
commands.Parent = game:GetService("ServerStorage")
local V, CF, rgb = Vector3.new, CFrame.new, Color3.fromRGB
local ink, white, cyan = rgb(30, 39, 57), rgb(237, 242, 249), rgb(115, 248, 255)
local gold, aqua, wood = rgb(255, 173, 48), rgb(46, 212, 188), rgb(178, 104, 55)
local nicknames = { Alma = "Pixel", Reef = "Bubbles" }
local crew, jobs, serial, paused = {}, {}, 0, false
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

local function status(r, state)
  if state == r.state then
    return
  end
  r.state = state
  if r.job then
    print("CITY_STATE " .. r.job.id .. " " .. state)
  end
  local review = state == "Review" and r.job
  r.player:SetAttribute("ReviewJob", review and review.id or 0)
  r.player:SetAttribute("ArchitectReview", review and review.reviewer == 0 or false)
  r.player:SetAttribute("CrewState", state)
end

-- Load the same character as a normal player, then weld the uniform to its limbs.
local function teammate(name, tint, home, side, skin, helmet, existing, loaded)
  local architect = side == 0
  local role = architect and "Architect" or "Builder"
  local account = existing or Instance.new("Player")
  if not existing then
    account.Name = name
    account.CanLoadCharacterAppearance = false
    account:SetAttribute("CrewRole", role)
    account.UserId = -101 - side
    account.Parent = game.Players
  end
  if not loaded then
    account:LoadCharacter()
  end
  local model = account.Character
  local human = model.Humanoid
  local root = model.HumanoidRootPart
  local head = model.Head
  local tall = model:FindFirstChild("UpperTorso") ~= nil
  local torso = tall and model.UpperTorso or model.Torso
  local height = tall and human.HipHeight + root.Size.Y / 2 or 3
  local r = {
    model = model,
    player = account,
    human = human,
    root = root,
    side = side,
    home = home,
    at = home,
    tint = tint,
    sparks = {},
    skin = skin,
    helmet = helmet,
    height = height,
  }
  human.DisplayName = (nicknames[name] or name) .. " / " .. role
  human.DisplayDistanceType = Enum.HumanoidDisplayDistanceType.None
  human.WalkSpeed = 10
  if not human:FindFirstChildOfClass("Animator") then
    Instance.new("Animator", human)
  end
  local pack = account:FindFirstChildOfClass("Backpack") or Instance.new("Backpack", account)
  -- The root is placed exactly once, at spawn. All later motion is physics driven.
  model:PivotTo(CF(home + V(0, height + 0.2, 0)) * CFrame.Angles(0, math.pi, 0))
  local function attach(p, body, offset)
    p.Massless = true
    p.Anchored = false
    p.CFrame = body.CFrame * offset
    local weld = Instance.new("Weld")
    weld.Part0 = body
    weld.Part1 = p
    weld.C0 = offset
    weld.Parent = p
  end
  local function piece(label, x, y, z, w, h, d, color, limb, angle)
    local body, origin = torso, V(0, tall and 3.25 or 3, 0)
    if limb then
      local s = math.sign(limb)
      local prefix = s == -1 and "Right" or "Left"
      if math.abs(limb) == 2 then
        body = model[prefix .. (tall and "Foot" or " Leg")]
        origin = V(s * 0.5, tall and 0.15 or 1, 0)
      elseif tall and y < 2.4 then
        body = model[prefix .. "Hand"]
        origin = V(s * 1.5, 2.14, 0)
      else
        body = model[prefix .. (tall and "UpperArm" or " Arm")]
        origin = V(s * 1.5, tall and 3.43 or 3, 0)
      end
    elseif y > 4 then
      body, origin = head, V(0, 4.55, 0)
    elseif tall and y < 2.5 then
      body, origin = model.LowerTorso, V(0, 2.2, 0)
    end
    local p = block(model, label, V(w, h, d), body.CFrame, color, false)
    attach(p, body, CF(V(x, y, z) - origin) * CFrame.Angles(0, 0, angle or 0))
    return p
  end
  local blue = rgb(36, 58, 91)
  local hair = side == 1 and rgb(95, 49, 29) or rgb(50, 32, 27)
  local uniform = architect and rgb(36, 63, 100)
    or (side < 0 and rgb(245, 151, 32) or rgb(255, 203, 40))
  for _, p in model:GetChildren() do
    if p:IsA("BasePart") and p ~= root then
      local leg = p.Name:find("Leg") or p.Name:find("Foot")
      p.Color = leg and blue or (p == head or p.Name:find("Hand")) and skin or uniform
      -- Coveralls stay visible while the R15 meshes stream in.
      if tall and (p.Name:find("Leg") or p.Name:find("LowerArm") or p.Name:find("Hand")) then
        local cover =
          block(model, "Workwear", p.Size * V(1.01, 0.98, 1.01), p.CFrame, p.Color, false)
        attach(cover, p, CF())
      end
    end
  end
  piece("Hair", 0, 4.69, 0.36, 1.16, 0.72, 0.54, hair)
  piece("Smile", 0, 4.31, -0.607, 0.25, 0.043, 0.055, hair)
  piece("HardHat", 0, 5.08, 0, 1.48, 0.54, 1.46, helmet)
  piece("Brim", 0, 4.88, -0.13, 1.68, 0.12, 1.85, helmet)
  piece("Ridge", 0, 5.36, 0, 0.23, 0.12, 1.35, helmet)
  piece("HelmetBadge", 0, 5.08, -0.741, 0.35, 0.21, 0.035, architect and blue or white)
  piece("Belt", 0, 2.16, 0, 2.07, 0.27, 1.08, ink)
  piece("Buckle", 0, 2.16, -0.56, 0.43, 0.21, 0.07, gold)
  piece("Jacket", 0, 3.16, 0, 2.04, 1.67, 1.03, tint)
  piece("Zip", 0, 3.21, -0.535, 0.14, 1.58, 0.07, architect and white or ink)
  if not architect then
    piece("Reflector", 0, 2.73, 0, 2.08, 0.17, 1.1, white)
  end
  for _, s in { -1, 1 } do
    local prefix = s == -1 and "Right " or "Left "
    piece("Eye", s * 0.22, 4.57, -0.565, 0.085, 0.17, 0.092, hair)
    piece("Grin", s * 0.155, 4.348, -0.59, 0.115, 0.045, 0.059, hair, nil, s * 0.7)
    piece("Sideburn", s * 0.59, 4.72, 0, 0.1, 0.35, 0.55, hair)
    if architect then
      piece("Frames", s * 0.245, 4.57, -0.618, 0.44, 0.27, 0.07, ink)
      piece("Lens", s * 0.245, 4.57, -0.66, 0.34, 0.18, 0.025, rgb(98, 167, 198))
      piece("Lapel", s * 0.28, 3.68, -0.56, 0.22, 0.69, 0.06, blue, nil, -s * 0.5)
    else
      piece("Goggles", s * 0.269, 4.57, -0.61, 0.54, 0.36, 0.115, ink)
      piece(
        "Lens",
        s * 0.269,
        4.57,
        -0.68,
        0.39,
        0.25,
        0.05,
        side < 0 and cyan or rgb(109, 196, 255)
      )
      piece("SafetyStripe", s * 0.65, 3.24, 0, 0.2, 1.52, 1.07, white)
      piece("Pouch", s * 0.75, 2.12, -0.59, 0.49, 0.43, 0.23, rgb(106, 65, 39))
    end

    piece("Sleeve", s * 1.5, 3.31, 0, 1.03, 1.4, 1.03, uniform, s)
    piece("Cuff", s * 1.5, 2.65, 0, 1.06, 0.16, 1.06, architect and white or tint, s)

    piece("Boot", s * 0.5, 0.29, -0.08, 1, 0.58, 1.18, architect and hair or ink, s * 2)
    piece("Sole", s * 0.5, 0.065, -0.08, 1, 0.13, 1.19, rgb(22, 26, 36), s * 2)
  end
  if architect then
    piece("Bridge", 0, 4.57, -0.65, 0.14, 0.066, 0.06, ink)
    piece("Blueprint", -1.5, 1.93, -0.61, 1.55, 1.23, 0.09, rgb(32, 110, 192), -1)
    for _, x in { -1.92, -1.48, -1.08 } do
      piece("PlanLine", x, 1.93, -0.67, 0.035, 0.82, 0.03, white, -1)
    end
    for _, y in { 1.54, 1.98, 2.32 } do
      piece("PlanLine", -1.5, y, -0.67, 0.91, 0.038, 0.03, white, -1)
    end
  else
    piece("Headlamp", 0, 5.08, -0.8, 0.22, 0.17, 0.1, white).Material = Enum.Material.Neon
  end
  local tool = Instance.new("Tool")
  tool.Name = architect and "Plans" or "Fabricator"
  tool.CanBeDropped = false
  local handle = block(
    tool,
    "Handle",
    architect and V(0.12, 0.12, 1.3) or V(0.58, 0.58, 0.78),
    root.CFrame,
    architect and gold or rgb(240, 87, 27),
    false
  )
  handle.Anchored = false
  handle.Massless = true
  if not architect then
    local nozzle = block(tool, "Nozzle", V(0.32, 0.32, 0.38), root.CFrame, ink, false)
    attach(nozzle, handle, CF(0, 0, -0.51))
    r.tip = block(tool, "Emitter", V(0.19, 0.19, 0.1), root.CFrame, cyan, true)
    attach(r.tip, handle, CF(0, 0, -0.74))
  end
  tool.Parent = pack
  r.tool = tool
  tool.Activated:Connect(function()
    if tool.Parent == model and human.Health > 0 then
      r.using = true
    end
  end)
  tool.Deactivated:Connect(function()
    r.using = false
  end)
  tool.Unequipped:Connect(function()
    r.using = false
  end)
  return r
end
local function clearFX(r)
  for _, p in r.sparks do
    p:Destroy()
  end
  table.clear(r.sparks)
  if r.beam then
    r.beam:Destroy()
    r.beam = nil
  end
end
-- Rook has Humanoid movement and physics queries, but no PathfindingService.
-- Prefer a clear corridor. Search locally around solid walls when it is blocked.
local flat = V(1, 0, 1)
local function corridor(r, a, b)
  local d = (b - a) * flat
  if d.Magnitude < 0.1 then
    return true
  end
  local perp = V(-d.Z, 0, d.X).Unit * 1.04
  for _, s in { 0, 1, -1 } do
    if
      workspace:Raycast(a + V(0, 2.2, 0) + perp * s, d, r.query)
      or workspace:Raycast(a + V(0, 4.25, 0) + perp * s, d, r.query)
    then
      return false
    end
  end
  return true
end
local function floorAt(r, point)
  local result = workspace:Raycast(point + V(0, 1.95, 0), V(0, -5, 0), r.query)
  if result and result.Normal.Y > 0.65 then
    return result.Position
  end
end
local function route(r, goal)
  local start = r.at
  local first = { at = start, cost = 0, score = 0, x = 0, z = 0 }
  local open = { first }
  local seen = { ["0/0"] = true }
  for visit = 1, 180 do
    if #open == 0 then
      break
    end
    if visit % 7 == 0 then
      coroutine.yield()
    end
    local best = 1
    for i, node in open do
      if node.score < open[best].score then
        best = i
      end
    end
    local node = table.remove(open, best)
    if (node.at - goal).Magnitude < 2 or corridor(r, node.at, goal) then
      local points = { goal }
      while node ~= first do
        table.insert(points, 1, node.at)
        node = node.parent
      end
      return points
    end
    for _, dir in { V(1, 0, 0), V(-1, 0, 0), V(0, 0, 1), V(0, 0, -1) } do
      local x, z = node.x + dir.X, node.z + dir.Z
      local key = x .. "/" .. z
      if not seen[key] then
        local at = floorAt(r, node.at + dir * 3.5)
        if at and corridor(r, node.at, at) then
          seen[key] = true
          local cost = node.cost + 3.5
          table.insert(open, {
            x = x,
            z = z,
            at = at,
            cost = cost,
            score = cost + (goal - at).Magnitude,
            parent = node,
          })
        end
      end
    end
  end
end
local function halt(r)
  if r.nav then
    r.human:Move(Vector3.zero)
    r.nav = nil
  end
end
local function navigate(r, goal, t)
  local h = r.human
  local nav = r.nav
  if not nav or nav.goal ~= goal then
    halt(r)
    r.query = RaycastParams.new()
    r.query.FilterDescendantsInstances = { r.model }
    r.query.RespectCanCollide = true
    nav = { goal = goal, points = { goal }, at = r.at, check = t + 0.65 }
    r.nav = nav
  end
  if nav.search then
    local ok, path = coroutine.resume(nav.search)
    if not ok then
      error(path)
    end
    if coroutine.status(nav.search) ~= "dead" then
      return "Planning"
    end
    nav.search = nil
    if not path then
      nav.retry = t + 2
      return "Blocked"
    end
    nav.points = path
    nav.check = t + 0.85
    nav.at = r.at
  end
  if nav.retry then
    if t < nav.retry then
      return "Blocked"
    end
    nav.retry = nil
    nav.points = { goal }
  end
  local target = nav.points[1]
  if #nav.points > 1 and (target - r.at).Magnitude < 1.35 then
    table.remove(nav.points, 1)
    target = nav.points[1]
  end
  local delta = (target - r.at) * flat
  local distance = delta.Magnitude
  local direction = distance > 0.01 and delta.Unit or Vector3.zero
  if t >= (nav.test or 0) or target ~= nav.next then
    nav.test = t + 0.16
    local ahead = direction * math.min(5, distance)
    local stuck = t >= nav.check and ((r.at - nav.at) * flat).Magnitude < 0.35
    if t >= nav.check then
      nav.check = t + 0.65
      nav.at = r.at
    end
    local gap = not floorAt(r, r.at + ahead)
    local barrier = not corridor(r, r.at, r.at + ahead)
    if barrier or gap or stuck then
      local canJump = (barrier or gap)
        and not stuck
        and corridor(r, r.at + V(0, 3, 0), r.at + V(0, 3, 0) + ahead)
        and floorAt(r, r.at + direction * math.min(8, distance))
      if canJump and not nav.jumped then
        h.Jump = true
        nav.jumped = t
      elseif not nav.jumped or t - nav.jumped > 0.85 then
        h:Move(Vector3.zero)
        nav.next = nil
        nav.search = coroutine.create(function()
          return route(r, goal)
        end)
        return "Planning"
      end
    end
    if nav.jumped and t - nav.jumped > 0.85 then
      nav.jumped = nil
    end
  end
  if nav.next ~= target or t >= (nav.refresh or 0) then
    h.WalkSpeed = distance > 12 and 16 or 10
    h:MoveTo(target)
    nav.next = target
    nav.refresh = t + 2
  end
  return "Walking"
end
local function face(r, point)
  local d = (point - r.at) * flat
  if d.Magnitude > 0.1 and r.root.CFrame.LookVector:Dot(d.Unit) < 0.996 then
    r.human.WalkSpeed = 0.1
    r.human:Move(d.Unit)
    r.turn = true
  elseif r.turn then
    r.human:Move(Vector3.zero)
    r.turn = false
  end
end
local function animate(r, t, dt, focus)
  local j = r.job
  local h = r.human
  r.at = r.root.Position - V(0, r.height, 0)
  local goal = j and j.site * V(3 * r.side, 0, 1.6) or r.home
  local held = j and (paused or j.paused)
  local physics = h:GetState().Name
  local air = physics == "Jumping" or physics == "Freefall"
  local walking = not held and (goal - r.at).Magnitude > 1.5
  local movement
  if walking then
    movement = navigate(r, goal, t)
  else
    halt(r)
    face(r, j and j.status == "building" and j.site.Position or focus or (r.at + V(0, 0, 1)))
  end
  local busy = j and j.status == "building" and j.step < 4 and not held and not walking and not air
  local equipped = busy or r.side == 0
  if equipped and r.tool.Parent ~= r.model then
    h:EquipTool(r.tool)
  end
  if equipped and not r.using then
    r.tool:Activate()
  end
  if not equipped and r.tool.Parent == r.model then
    r.tool:Deactivate()
    h:UnequipTools()
  end
  local state = movement or "Available"
  if r.side == 0 then
    state = r.reviewing and "Review" or paused and "Paused" or focus and "Inspecting" or "Architect"
  elseif j then
    state = j.status == "review" and "Review" or held and "Paused" or movement or "Building"
  end
  status(r, state)
  local jumping = physics == "Jumping" or r.nav and r.nav.jumped and t - r.nav.jumped < 0.18
  local motion = jumping and "Jump"
    or physics == "Freefall" and "Fall"
    or movement == "Walking" and (h.WalkSpeed > 12 and "Run" or "Walk")
    or state == "Available" and "Idle"
    or state
  if motion ~= r.motion then
    r.motion = motion
    r.player:SetAttribute("CrewMotion", motion)
  end
  r.working = busy and r.using
  if r.working then
    local tip = r.tip.Position
    local targetPart = j.layers[j.step + 1]:FindFirstChildWhichIsA("Part")
    if targetPart then
      local edge = targetPart:FindFirstChildOfClass("SelectionBox")
      if edge then
        edge.LineThickness = 0.035 + 0.014 * math.sin(t * 6)
      end
    end
    local aim = (targetPart and targetPart.Position or j.site.Position)
      + V(math.sin(t * 3) * 0.24, 0.08, 0)
    local frame = CFrame.lookAt((tip + aim) * 0.5, aim)
    local size = V(0.055, 0.055, (aim - tip).Magnitude)
    r.beam = r.beam or block(r.model, "BuildBeam", size, frame, cyan, true)
    r.beam.CFrame = frame
    r.beam.Size = size
    for k = 1, 5 do
      local u = (t * 1.45 + k / 5) % 1
      local size = 0.08 + 0.14 * (1 - u)
      local pos = tip:Lerp(aim, u)
        + V(math.sin(k * 12) * u, math.sin(u * math.pi) * 0.6, math.cos(k * 9) * u)
      local frame = CF(pos) * CFrame.Angles(t * 4, k, t * 3)
      local p = r.sparks[k]
        or block(r.model, "Spark", V(size, size, size), frame, k % 2 == 0 and cyan or r.tint, true)
      p.CFrame = frame
      p.Size = V(size, size, size)
      r.sparks[k] = p
    end
  elseif #r.sparks > 0 then
    clearFX(r)
  end
end

-- Every step adds actual parts. Previews are nonblocking and can be removed as a group.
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
  send({
    id = j.id,
    quest = j.quest,
    kind = j.kind,
    worker = j.worker,
    reviewer = j.reviewer,
    status = j.status,
    step = j.step,
    paused = j.paused,
    checked = j.checked,
    starter = j.starter,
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
    j.preview:Destroy()
    j.preview = nil
    j.layers = nil
    clearFX(crew[j.worker])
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
local function siteFor(r, starter)
  local root = player.Character and player.Character:FindFirstChild("HumanoidRootPart")
  if not root and not starter then
    return
  end
  local origin = starter or root.Position
  local dir = starter and V(0, 0, -1) or root.CFrame.LookVector * V(1, 0, 1)
  if dir.Magnitude < 0.1 then
    dir = V(0, 0, -1)
  end
  local forward = dir.Unit
  local right = V(-forward.Z, 0, forward.X)
  for n = 0, 5 do
    local pos = origin + forward * (10 + n * 9) + right * ((starter and 7.4 or 5) * r.side)
    local hit = workspace:Raycast(pos + V(0, 3, 0), V(0, -16, 0))
    if not hit and not starter then
      continue
    end
    local point = V(pos.X, hit and hit.Position.Y or origin.Y - 0.12, pos.Z)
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
local function assign(index, kind, starter, old, chosen, quest, reviewer)
  local r = crew[index]
  if not r or not recipes[kind] or r.job ~= old then
    return send({ error = "Choose an available worker and a supported build." })
  end
  local site = chosen or old and old.site or siteFor(r, starter)
  if not site then
    return send({ error = "Move to open ground and try again." })
  end
  if old then
    old.model:Destroy()
    jobs[old.id] = nil
    old.status = "removed"
    report(old)
  end
  serial += 1
  local j = {
    quest = quest or (old and old.quest),
    starter = starter ~= nil,
    id = serial,
    worker = index,
    reviewer = reviewer or (old and old.reviewer) or index,
    kind = kind,
    site = site,
    model = folder("CrewBuild" .. serial),
    step = 0,
    elapsed = 0,
    status = "building",
    paused = false,
  }
  blueprint(j)
  jobs[serial] = j
  r.job = j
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
  pins[n] = { site = site, marker = marker }
  send({ pins = n })
end
local function buildAtPins(value)
  local batch, seen = {}, {}
  for token in value:gmatch("[^,]+") do
    local worker, kind = token:match("^([12]) (%a+)$")
    local index = tonumber(worker)
    if not index or seen[index] or not recipes[kind] or crew[index].job then
      return send({ error = "Select an available worker for each point." })
    end
    seen[index] = true
    table.insert(batch, { index, kind })
  end
  if #batch == 0 or #batch ~= #pins then
    return send({ error = "Select one point per build." })
  end
  for i, item in batch do
    assign(item[1], item[2], nil, nil, pins[i].site)
  end
  clearPins()
end
local architect
commands.Event:Connect(function(op, value)
  if op == "pin" then
    pinSite(value)
  elseif op == "clearPins" then
    clearPins()
  elseif op == "buildAtPins" then
    buildAtPins(value)
  elseif op == "quest" then
    local index, kind, quest, role = value:match("^([12]) (%a+) (CV%-%d+)(.*)$")
    if not quest or (role ~= "" and role ~= " architect") then
      return send({ error = "Choose a quest and a build." })
    end
    for _, job in jobs do
      if job.quest == quest then
        return send({ error = "This quest already has a build." })
      end
    end
    assign(tonumber(index), kind, nil, nil, nil, quest, role == " architect" and 0 or nil)
  elseif op == "assign" then
    local index, kind = value:match("^([12]) (%a+)$")
    assign(tonumber(index), kind)
  elseif op == "pauseAll" or op == "resumeAll" then
    paused = op == "pauseAll"
    if paused then
      for _, r in crew do
        clearFX(r)
      end
    end
    send({ paused = paused })
  else
    local id, kind = value:match("^(%d+) ?(%a*)$")
    local j = jobs[tonumber(id)]
    if not j then
      return send({ error = "This build is no longer available." })
    end
    local r = crew[j.worker]
    if op == "remove" then
      if j.preview then
        j.preview:Destroy()
      end
      j.model:Destroy()
      jobs[j.id] = nil
      if r.job == j then
        r.job = nil
        clearFX(r)
      end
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
      r.job = nil
      j.status = "kept"
    elseif op == "edit" and j.status == "review" then
      return assign(j.worker, kind, nil, j)
    elseif (op == "pause" or op == "resume") and j.status == "building" then
      j.paused = op == "pause"
      if j.paused then
        clearFX(r)
      end
    else
      return send({ error = "This build has already changed." })
    end
    report(j)
  end
end)
local pad = workspace:FindFirstChild("ClearviewSpawn")
local root = player.Character and player.Character:FindFirstChild("HumanoidRootPart")
local base = pad and pad.Position or (root and root.Position - V(0, 3, 0)) or V(0, 0, 0)
local ground = base - V(0, pad and pad.Size.Y / 2 or 0, 0)
crew[1] = teammate("Pip", rgb(251, 112, 25), ground + V(-6, 0, -6), -1, rgb(201, 129, 84), gold)
crew[2] = teammate("Reef", rgb(116, 164, 244), ground + V(6, 0, -6), 1, rgb(248, 190, 139), gold)
architect =
  teammate("Alma", rgb(65, 103, 158), ground + V(-1.8, 0, -6.5), 0, rgb(226, 154, 103), white)
send({ ready = true, paused = false })
if pad then
  assign(1, "lights", base)
end
-- Preserve the assignment across a normal automatic respawn. Standalone
-- simulations without character auto-loading use the same LoadCharacter path.
local function recover(r, time)
  local p = r.player
  if p.Character == r.model and r.model.Parent and r.root.Parent and r.human.Health > 0 then
    return r
  end
  if not r.retryAt then
    r.retryAt = time + game.Players.RespawnTime + 0.2
    r.working = false
    if r.model.Parent then
      clearFX(r)
    end
    p:SetAttribute("CrewState", "Respawning")
    p:SetAttribute("ReviewJob", 0)
    p:SetAttribute("ArchitectReview", false)
    if r.job then
      print("CITY_STATE " .. r.job.id .. " Respawning")
    end
  end
  local ready = p.Character and p.Character ~= r.model and p.Character.Parent
  if not ready and time < r.retryAt then
    return r
  end
  if r.tool.Parent then
    r.tool:Destroy()
  end
  local replacement = teammate(p.Name, r.tint, r.home, r.side, r.skin, r.helmet, p, ready)
  replacement.job = r.job
  return replacement
end
local time, lag = 0, 0
game:GetService("RunService").Heartbeat:Connect(function(dt)
  time += dt
  lag += dt
  if lag < 0.05 then
    return
  end
  local focus
  for index, old in crew do
    local r = recover(old, time)
    crew[index] = r
    if r.retryAt then
      continue
    end
    local j = r.job
    animate(r, time, lag)
    if j and r.working then
      j.elapsed += lag
      if j.elapsed >= 1.65 then
        j.elapsed -= 1.65
        advance(j)
      end
    end
    if j and j.status == "building" and not j.paused then
      focus = r.at
    end
  end
  architect = recover(architect, time)
  if not architect.retryAt then
    architect.reviewing = crew[1].player:GetAttribute("ArchitectReview")
      or crew[2].player:GetAttribute("ArchitectReview")
    animate(architect, time, lag, focus)
  end
  lag = 0
end)
