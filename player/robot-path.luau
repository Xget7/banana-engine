local frames = game:GetService("RunService")
local players = game:GetService("Players")
local debris = game:GetService("Debris")
local rgb, V, CF = Color3.fromRGB, Vector3.new, CFrame.new
local white, orange = rgb(244, 245, 250), rgb(255, 150, 40)
local flat = CFrame.Angles(0, 0, math.rad(90))
local level = V(1, 0, 1)
local dice = Random.new()

local stroll, hurry = 9, 40
local depth = 7
local gap = 6
local stride = 4
local climb = 3
local near = 13
local portalSize = 6.6
local arm = 4.4
local retreat = 2.6

local trades = {
  interviewer = { leisure = "read", color = white, acts = { "talk", "listen", "sketch" } },
  designer = { leisure = "sunbathe", color = rgb(255, 122, 168), acts = { "sketch", "listen" } },
  planner = { leisure = "read", color = white, acts = { "type", "sketch", "survey" } },
  models = { leisure = "nap", color = rgb(255, 128, 28), acts = { "lift", "hammer" } },
  map = { leisure = "sunbathe", color = rgb(74, 172, 92), acts = { "survey", "lift", "sketch" } },
  gameplay = { leisure = "read", color = rgb(228, 36, 44), acts = { "hammer", "pull", "type" } },
  ui = { leisure = "nap", color = rgb(120, 112, 255), acts = { "swipe", "type", "sketch" } },
  vfx = { leisure = "sunbathe", color = rgb(150, 84, 255), acts = { "conduct", "burst" } },
  sfx = { leisure = "nap", color = rgb(20, 176, 176), acts = { "listen", "conduct", "type" } },
  animation = { leisure = "sunbathe", color = orange, acts = { "conduct", "dance", "pull" } },
  testing = { leisure = "read", color = rgb(150, 214, 44), acts = { "play", "hop", "listen" } },
  supervisor = {
    leisure = "read",
    color = rgb(255, 200, 50),
    acts = { "conduct", "survey", "pull" },
  },
}

local crew = workspace:WaitForChild("CityRobots")
local scenery = Instance.new("Folder")
scenery.Name = "RobotPaths"
scenery.Parent = workspace

local function piece(parent, size, frame, color, glow)
  local part = Instance.new("Part")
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

local function kit(model, color)
  local folder = Instance.new("Folder")
  folder.Name = model.Name
  folder.Parent = scenery
  local load = piece(folder, V(1.1, 1.1, 1.1), CF(0, -40, 0), color, true)
  load.Transparency = 1
  local source = piece(folder, V(0.2, 0.2, 0.2), CF(0, -40, 0), color)
  source.Transparency = 1
  local spark = Instance.new("ParticleEmitter")
  spark.Color = ColorSequence.new(color)
  spark.Size = NumberSequence.new(0.24, 0)
  spark.Lifetime = NumberRange.new(0.4, 0.8)
  spark.Speed = NumberRange.new(3, 6)
  spark.SpreadAngle = Vector2.new(60, 60)
  spark.LightEmission = 0.7
  spark.Rate = 16
  spark.Enabled = false
  spark.Parent = source
  return { folder = folder, load = load, source = source, spark = spark }
end

local function opening()
  local hatch = piece(scenery, V(0.1, 4.4, 4.4), CF(0, -40, 0), white)
  hatch.Transparency = 1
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

local function portal(color)
  local ring = piece(scenery, V(0.1, 0.1, 0.1), CF(0, -40, 0), color, true)
  ring.Shape = Enum.PartType.Cylinder
  local core = piece(ring, V(0.1, 0.1, 0.1), CF(0, -40, 0), color:Lerp(rgb(12, 8, 28), 0.8))
  core.Shape = Enum.PartType.Cylinder
  local motes = Instance.new("ParticleEmitter")
  motes.Color = ColorSequence.new(color)
  motes.Size = NumberSequence.new(0.35, 0)
  motes.Lifetime = NumberRange.new(0.4, 0.8)
  motes.Speed = NumberRange.new(3, 7)
  motes.SpreadAngle = Vector2.new(50, 50)
  motes.EmissionDirection = Enum.NormalId.Right
  motes.LightEmission = 0.7
  motes.Rate = 50
  motes.Parent = ring
  return function(frame, open)
    local wide = math.max(portalSize * open, 0.1)
    ring.Size = V(0.1, wide, wide)
    ring.CFrame = frame
    core.Size = V(0.16, wide * 0.86, wide * 0.86)
    core.CFrame = frame
    motes.Enabled = open > 0.6
    if open <= 0 then
      ring.Transparency, core.Transparency = 1, 1
      debris:AddItem(ring, 1)
    end
  end
end

local ready, calls = {}, {}
local claims = {}
local function unclaimed(model, place)
  for other, claimed in claims do
    if other ~= model and ((claimed - place) * level).Magnitude < gap then
      return false
    end
  end
  return true
end
local function spread(model, place, side)
  while not unclaimed(model, place) do
    place += side * gap
  end
  return place
end

local reach = 12
local function beside(model, center, size, from)
  local character = players.LocalPlayer.Character
  local toward = character and (character:GetPivot().Position - center) * V(1, 0, 1)
  if not size or not toward or toward.Magnitude < 0.1 then
    return spread(model, center, Vector3.xAxis)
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
  place = spread(model, place, side)
  return place, center + toward - place
end

local function facing(way)
  return math.deg(math.atan2(-way.X, -way.Z))
end
local function creator()
  local character = players.LocalPlayer.Character
  return character and character:GetPivot().Position
end

local solid = RaycastParams.new()
solid.RespectCanCollide = true
local function ignoreActors()
  local ignored = { crew, scenery }
  for _, player in players:GetPlayers() do
    if player.Character then
      table.insert(ignored, player.Character)
    end
  end
  solid.FilterDescendantsInstances = ignored
end
local function ground(place, above, below)
  local hit = workspace:Raycast(place + V(0, above, 0), V(0, -above - below, 0), solid)
  return hit and hit.Material ~= Enum.Material.Water and hit.Position or nil
end

local sights, extent, looked = {}, 60, -math.huge
local function look()
  if os.clock() - looked < 10 then
    return
  end
  looked = os.clock()
  ignoreActors()
  sights, extent = {}, 60
  local home = crew:GetAttribute("Site").Position
  local left = 600
  local function visit(parent, deep)
    for _, item in parent:GetChildren() do
      left -= 1
      if left < 0 then
        return
      end
      local ours = item == crew or item == scenery or item:FindFirstChildOfClass("Humanoid")
      local shown = item:IsA("Model") or item:IsA("BasePart") and item.Transparency < 0.9
      if ours or item:IsA("Terrain") then
        continue
      end
      local frame, size
      if shown and item:IsA("Model") then
        frame, size = item:GetBoundingBox()
      elseif shown then
        frame, size = item.CFrame, item.Size
      end
      if size and size.Y >= 1 and math.max(size.X, size.Z) <= 48 then
        local right, back = frame.RightVector, frame.LookVector
        local wide = math.abs(right.X) * size.X + math.abs(back.X) * size.Z
        local long = math.abs(right.Z) * size.X + math.abs(back.Z) * size.Z
        table.insert(sights, { center = frame.Position, wide = wide, long = long })
        extent = math.max(extent, ((frame.Position - home) * level).Magnitude + 12)
      elseif deep < 4 and not item:IsA("BasePart") then
        visit(item, deep + 1)
      end
    end
  end
  visit(workspace, 1)
  extent = math.min(extent, 500)
end

local function free(model, place)
  local person = creator()
  if person and ((person - place) * level).Magnitude < gap + 2 then
    return false
  end
  return unclaimed(model, place)
end
local function walkable(from, to)
  local way = (to - from) * level
  if workspace:Raycast(from + V(0, climb + 0.5, 0), way, solid) then
    return
  end
  local count = math.max(math.ceil(way.Magnitude / stride), 1)
  local last = from
  for i = 1, count do
    local under = from + way * (i / count)
    local floor = ground(V(under.X, last.Y, under.Z), climb, climb)
    if not floor then
      return
    end
    last = floor
  end
  return last
end
local function wander(model, at, last)
  look()
  local home = crew:GetAttribute("Site").Position
  for try = 1, 12 do
    local sight = #sights > 0 and try % 3 ~= 0 and sights[dice:NextInteger(1, #sights)]
    local place, target
    if sight and sight == last then
      continue
    elseif sight then
      local person = try % 3 == 1 and creator() or at
      local away = (person - sight.center) * level
      local angle = math.atan2(away.X, away.Z) + dice:NextNumber(-1.2, 1.2)
      local side = V(math.sin(angle), 0, math.cos(angle))
      local out = (math.abs(side.X) * sight.wide + math.abs(side.Z) * sight.long) / 2 + 3
      target = sight.center
      place = target + side * out
    else
      local angle = dice:NextNumber(0, 2 * math.pi)
      place = at + V(math.sin(angle), 0, math.cos(angle)) * dice:NextNumber(14, 44)
    end
    local inside = ((place - home) * level).Magnitude <= extent
    local floor = inside and free(model, place) and walkable(at, place)
    if floor then
      return floor, target, sight or last
    end
  end
  return at, nil, last
end

local margin = 3
local function footprint(model)
  local center = model:GetAttribute("Center")
  return center and { center = center, size = model:GetAttribute("Size") or V(8, 0, 8) }
end
local function within(area, place)
  local off = place - area.center
  local slack = margin + 0.5
  return math.abs(off.X) <= area.size.X / 2 + slack and math.abs(off.Z) <= area.size.Z / 2 + slack
end
local function patrol(model, at, area)
  ignoreActors()
  local center = area.center
  local wide, long = area.size.X / 2 + margin, area.size.Z / 2 + margin
  local arrived = within(area, at)
  local away = (arrived and at or creator() or at) - center
  local base = math.atan2(away.X / wide, away.Z / long)
  local arc = math.min(1.4, 24 / math.max(wide, long))
  local roomy = math.min(area.size.X, area.size.Z) > 16
  local function edge(angle)
    local x, z = math.sin(angle), math.cos(angle)
    local out = 1 / math.max(math.abs(x), math.abs(z))
    if arrived and roomy then
      out *= dice:NextNumber(0.4, 1)
    end
    return center + V(x * out * wide, 0, z * out * long)
  end
  local function floorAt(place)
    return ground(place, climb, climb) or ground(place, 60, 200)
  end
  for try = 1, 12 do
    local way = try % 2 == 0 and 1 or -1
    local turned = arrived and dice:NextNumber(0.4, 1) * arc or math.pi / 2 - (try - 1) // 2 * 0.3
    local place = edge(base + way * turned)
    local floor = free(model, place)
      and (arrived and walkable(at, place) or not arrived and floorAt(place))
    if floor then
      return floor, arrived
    end
  end
  if arrived then
    return at, true
  end
  local place = edge(base + math.pi / 2)
  return floorAt(place) or place, false
end

local function approach(model, at)
  local person = creator()
  local away = person and (at - person) * level
  if not away or away.Magnitude < near + 4 or crew:GetAttribute("Calm") then
    return at
  end
  ignoreActors()
  for _, turn in { 0, 35, -35, 70, -70 } do
    local place = person + CFrame.Angles(0, math.rad(turn), 0) * away.Unit * near
    place = V(place.X, at.Y, place.Z)
    local floor = free(model, place) and walkable(at, place)
    if floor then
      return floor
    end
  end
  return at
end

local focus = {
  choosing = "consider",
  thinking = "think",
  checking = "inspect",
  repair = "repair",
  starting = "observe",
}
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
  local trade = trades[model:GetAttribute("Role")]
  if not trade then
    return
  end
  local root = model:WaitForChild("HumanoidRootPart")
  local height = model:WaitForChild("Humanoid").HipHeight + root.Size.Y / 2
  local set = kit(model, trade.color)
  local lane = model:GetAttribute("Lane") or 1
  local start = crew:GetAttribute("Site") * CF((lane // 2) * (lane % 2 == 0 and gap or -gap), 0, 0)
  local at, yaw, sunk = start.Position, facing(start.LookVector), depth
  local goal, step, attempt = at, nil, 1
  local plan, clock, turns = {}, 0, 0
  local pace, walk = stroll, "walk"
  local seen, greeted
  local gone, handoff

  local function building()
    return step == "work" or step == "playtesting"
  end
  local function calm()
    return crew:GetAttribute("Calm")
  end
  local function pose(name)
    model:SetAttribute("Pose", name)
    local sparks = step == "work" and busy[name] == true and not calm()
    if set.spark.Enabled and not sparks then
      set.spark:Clear()
    end
    set.spark.Enabled = sparks
    if step ~= "handoff" then
      set.load.Transparency = step == "work" and name == "carry" and 0 or 1
    end
  end
  local function turn(target, dt)
    local angle = (target - yaw + 180) % 360 - 180
    yaw += calm() and angle or math.clamp(angle, -300 * dt, 300 * dt)
  end
  local function stand()
    root.CFrame = CF(at + V(0, height - sunk, 0)) * CFrame.Angles(0, math.rad(yaw), 0)
    set.load.CFrame = handoff and handoff.load and CF(handoff.load) * root.CFrame.Rotation
      or root.CFrame * CF(0, 0.5, -1.7)
    set.source.CFrame = root.CFrame * CF(0, 0.4, -2.4)
  end
  local function toCreator()
    local person = creator()
    local way = person and (person - at) * level
    return way and way.Magnitude > 0.1 and facing(way) or yaw
  end
  local function settle(name)
    goal = at
    plan = { { pose = name, yaw = toCreator() } }
  end
  local function wait(rest, time)
    goal = approach(model, at)
    plan = { { pose = "wave", time = 2, watch = true }, { pose = rest, time = time, watch = true } }
  end
  local function release()
    if handoff and calls[handoff.receiver] == model then
      calls[handoff.receiver] = nil
    end
  end
  local function swallow(plane, way)
    for _, part in model:GetDescendants() do
      if part:IsA("BasePart") then
        local beyond = plane and (part.Position - plane):Dot(way) > 0
        part.LocalTransparencyModifier = beyond and 1 or 0
      end
    end
  end
  local function vanish()
    gone, sunk = true, depth
    claims[model] = nil
  end
  local function hands(root)
    return (root.CFrame * CF(0, 0.5, -1.7)).Position
  end
  local function pass(dt)
    local state = handoff
    local receiver = state.receiver
    if calm() or not receiver or not state.given and not receiver.Parent then
      release()
      set.load.Transparency = 1
      if calm() or not receiver then
        vanish()
        return
      end
      state.given, state.landed = 0, true
    end
    local there = ready[receiver] or claims[receiver] or at
    local way = (there - at) * level
    local left = way.Magnitude - arm
    if not state.given then
      set.load.Transparency = 0
      if way.Magnitude > 0.1 then
        turn(facing(way), dt)
      end
      if left > 0.1 then
        state.pace = math.max(state.pace or hurry, left / 1.5)
        at += way.Unit * math.min(left, math.clamp(left * 4, stroll, state.pace) * dt)
        local floor = ground(at, climb + 4, 60)
        local rise = (floor and floor.Y or there.Y) - at.Y
        at += V(0, math.clamp(rise, -16 * dt, 16 * dt), 0)
        pose("carry")
        return
      end
      pose("offer")
      clock = ready[receiver] and clock + dt or 0
      if clock > 0.25 then
        state.given = 0
      end
      return
    end
    state.given += dt
    local time = state.given
    if not state.landed then
      local part = math.min(time / 0.5, 1)
      local eased = part * part * (3 - 2 * part)
      local target = receiver:FindFirstChild("HumanoidRootPart")
      if target then
        state.load = hands(root):Lerp(hands(target), eased)
          + V(0, math.sin(part * math.pi) * 0.9, 0)
      end
      if time > 0.9 then
        local size = math.max(1.1 * (1 - (time - 0.9) / 0.3), 0.05)
        set.load.Size = V(size, size, size)
      end
      if time >= 1.2 then
        state.landed = true
        set.load.Transparency = 1
        release()
      end
    end
    local since = time - 0.6
    if since < 0 then
      return
    end
    if not state.show then
      local back = CFrame.Angles(0, math.rad(yaw), 0)
      state.back = back.LookVector * -1
      state.from = at
      state.frame = CF(at + state.back * retreat + V(0, portalSize / 2 - 0.3, 0))
        * back
        * CFrame.Angles(0, math.rad(90), 0)
      state.show = portal(trade.color)
    end
    if since < 0.35 then
      state.show(state.frame, math.sin(since / 0.35 * math.pi / 2))
      pose("rest")
    elseif not gone then
      state.show(state.frame, 1)
      pose("walk")
      local moved = math.min((since - 0.35) * 4, retreat + 1.6)
      at = state.from + state.back * moved
      swallow(state.frame.Position, state.back)
      if moved >= retreat + 1.6 then
        state.closing = since
        vanish()
      end
    elseif state.closing then
      local open = 1 - (since - state.closing) / 0.3
      state.show(state.frame, math.max(open, 0))
      if open <= 0 then
        state.closing = nil
      end
    end
  end
  local function aim()
    clock = 0
    pace, walk = stroll, "walk"
    if building() then
      local testing = step == "playtesting"
      local act = testing and "playtest" or trade.acts[turns % #trade.acts + 1]
      local before = trade.acts[(turns - 1) % #trade.acts + 1]
      turns += 1
      walk = testing and "playwalk" or before == "lift" and "carry" or "walk"
      local area = footprint(model)
      if area then
        local arrived = within(area, at)
        if arrived and calm() then
          goal = at
        else
          goal, arrived = patrol(model, at, area)
        end
        pace = arrived and stroll or hurry
        local way = (area.center - goal) * level
        local ahead = way.Magnitude > 0.1 and facing(way) or yaw
        plan = { { pose = act, yaw = ahead, time = dice:NextNumber(2.8, 4.4) } }
        if arrived and not testing then
          table.insert(plan, 1, { pose = "point", yaw = ahead, time = dice:NextNumber(1.6, 2.6) })
        end
        claims[model] = goal
        return
      end
      if turns == 1 or calm() then
        goal = at
        plan = { { pose = act, time = 2.4 } }
        return
      end
      local target
      goal, target, seen = wander(model, at, seen)
      local way = target and (target - goal) * level
      local ahead = way and way.Magnitude > 0.1 and facing(way) or nil
      plan = {
        { pose = testing and act or "point", yaw = ahead, time = dice:NextNumber(1.6, 2.6) },
        { pose = act, yaw = ahead, time = dice:NextNumber(2.8, 4.4) },
      }
    elseif step == "queue" then
      goal = at
      plan = { { pose = "rest", time = 2 }, { pose = trade.leisure, yaw = toCreator() } }
    elseif step == "check" then
      goal = at
      plan = { { pose = "rest" } }
    elseif step == "review" then
      settle("idle")
      local center = model:GetAttribute("Center")
      if center then
        local place, toward = beside(model, center, model:GetAttribute("Size"), at)
        goal, pace = place, hurry
        plan[1].yaw = toward and facing(toward) or yaw
      end
    elseif step == "greet" then
      if greeted then
        settle("listen")
        plan[1].watch = true
      else
        wait("listen")
      end
      greeted = true
    elseif step == "asks" then
      wait("idle", 6)
    elseif step == "handoff" then
      settle("rest")
      local receiver = crew:FindFirstChild(model:GetAttribute("To") or "")
      handoff = { receiver = receiver }
      if receiver then
        calls[receiver] = model
      end
    elseif step == "home" then
      settle("wave")
      plan[1].time = 1.2
      table.insert(plan, { pose = "wave", sink = true })
    else
      settle(({ stuck = "slump", done = "dance" })[step] or "idle")
    end
    claims[model] = goal
  end
  local function change()
    local fresh = model:GetAttribute("Step")
    local tries = model:GetAttribute("Attempt") or 1
    if fresh == step and tries == attempt then
      return
    end
    release()
    if handoff and handoff.show then
      handoff.show(handoff.frame, 0)
    end
    if gone then
      swallow()
    end
    step, attempt = fresh, tries
    gone, handoff = false, nil
    set.load.Size = V(1.1, 1.1, 1.1)
    set.folder.Parent = if step == "work" or step == "handoff" then scenery else nil
    aim()
  end
  ignoreActors()
  model:GetAttributeChangedSignal("Step"):Connect(change)
  model:GetAttributeChangedSignal("Attempt"):Connect(change)
  for _, name in { "Center", "Size" } do
    model:GetAttributeChangedSignal(name):Connect(function()
      local area = building() and footprint(model)
      if step == "review" or area and not within(area, goal) then
        aim()
      end
    end)
  end
  change()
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
      release()
      if handoff and handoff.show then
        handoff.show(handoff.frame, 0)
      end
      claims[model], ready[model], calls[model] = nil, nil, nil
      set.folder:Destroy()
      hatch:Destroy()
      return
    end
    dt = math.min(dt, 0.1)
    local way = (goal - at) * level
    local focused = step == "work" and focus[model:GetAttribute("Activity")]
    local held = building() and model:FindFirstChildOfClass("Highlight")
    local now = plan[1]
    ready[model] = sunk == 0 and at or nil
    local caller = calls[model]
    if gone then
      if handoff and (handoff.closing or not handoff.landed) then
        pass(dt)
      end
    elseif step == "home" and plan[1].sink then
      sunk = calm() and depth or math.min(sunk + math.max(3, sunk * 3) * dt, depth)
      pose("wave")
    elseif sunk > 0 then
      if sunk > depth - 0.5 then
        at, yaw = goal, plan[1].yaw or yaw
        hatch.CFrame = CF(at + V(0, 0.1, 0)) * flat
      end
      sunk = calm() and 0 or math.max(sunk - math.max(3, sunk * 3) * dt, 0)
      pose(building() and (focused or "rest") or now.pose)
      if sunk == 0 then
        dust.Enabled = false
        debris:AddItem(hatch, 1)
      end
    elseif handoff then
      pass(dt)
    elseif caller then
      local toward = (caller.HumanoidRootPart.Position - at) * level
      if toward.Magnitude > 0.1 then
        turn(facing(toward), dt)
      end
      pose(toward.Magnitude < arm + 3 and "offer" or "rest")
    elseif focused and (held or pace == stroll or way.Magnitude <= 0.05) then
      local center = model:GetAttribute("Center")
      local toward = center and (center - at) * level
      if toward and toward.Magnitude > 0.1 then
        turn(facing(toward), dt)
      end
      pose(focused)
    elseif held and way.Magnitude > 0.05 then
      pose(plan[#plan].pose)
    elseif way.Magnitude > 0.05 then
      local speed = math.clamp(way.Magnitude / 2, stroll, pace)
      at += way.Unit * (calm() and way.Magnitude or math.min(way.Magnitude, speed * dt))
      local above = building() and pace == stroll and climb or math.max(goal.Y - at.Y, 0) + climb
      local floor = ground(at, above, 60)
      local rise = (floor and floor.Y or goal.Y) - at.Y
      at += V(0, calm() and rise or math.clamp(rise, -16 * dt, 16 * dt), 0)
      turn(facing(way), dt)
      pose(focused and "walk" or walk)
    else
      turn(now.watch and toCreator() or now.yaw or yaw, dt)
      pose(now.pose)
      clock += dt
      if now.time and clock >= now.time and not calm() and not held then
        clock = 0
        table.remove(plan, 1)
        if #plan == 0 then
          aim()
        end
      end
    end
    stand()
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

local seen = "away"
frames:BindToRenderStep("RobotCreator", Enum.RenderPriority.Last.Value, function()
  local character = players.LocalPlayer and players.LocalPlayer.Character
  local head = character and character:FindFirstChild("Head")
  local found = "away"
  if head and #crew:GetChildren() > 0 then
    local point, visible =
      workspace.CurrentCamera:WorldToViewportPoint(head.Position + V(0, head.Size.Y / 2 + 0.6, 0))
    if visible then
      found = string.format("%.0f %.0f 0", point.X, point.Y)
    end
  end
  if found ~= seen then
    seen = found
    print("CITY_ROBOT creator " .. found)
  end
end)
