local players = game:GetService("Players")
local commands = Instance.new("BindableEvent")
commands.Name = "CityRobots"
commands.Parent = game:GetService("ServerStorage")
local crew = Instance.new("Folder")
crew.Name = "CityRobots"
crew.Parent = workspace
local states = { ready = true, working = true, waiting = true, done = true, stub = true }
local steps = {
  greet = true,
  queue = true,
  work = true,
  playtesting = true,
  asks = true,
  check = true,
  review = true,
}
local activities = {
  choosing = true,
  thinking = true,
  writing = true,
  checking = true,
  repair = true,
  starting = true,
}
local finishes = {
  passed = { { 0, "check" }, { 4, "done" }, { 10 } },
  accepted = { { 0, "done" }, { 5, "home" }, { 9 } },
  stuck = { { 0, "stuck" }, { 5, "home" }, { 9 } },
  home = { { 0, "home" }, { 5 } },
  handoff = { { 0, "handoff" }, { 9 } },
}

local unsupported = false
local function build(role)
  local description = Instance.new("HumanoidDescription")
  local made, model = pcall(function()
    return players:CreateHumanoidModelFromDescription(description, Enum.HumanoidRigType.R15)
  end)
  if not made then
    unsupported = true
    warn("Robots need a newer simulation", model)
    return
  end
  model.Name = role
  model:SetAttribute("Role", role)
  local humanoid = model.Humanoid
  humanoid.DisplayDistanceType = Enum.HumanoidDisplayDistanceType.None
  if not humanoid:FindFirstChildOfClass("Animator") then
    Instance.new("Animator").Parent = humanoid
  end
  for _, limb in model:GetChildren() do
    if limb:IsA("BasePart") then
      limb.CanCollide = false
      limb.CanQuery = false
      limb.CanTouch = false
    end
  end
  model.HumanoidRootPart.Anchored = true
  return model
end
local route = Vector3.new(38, 7, 9)
local function spot(at, look, angle, ignored)
  local ahead = CFrame.Angles(0, math.rad(angle), 0) * look
  local center = at + ahead * 40
  local params = RaycastParams.new()
  params.FilterDescendantsInstances = ignored
  local hit = workspace:Raycast(center + Vector3.new(0, 20, 0), Vector3.new(0, -120, 0), params)
  if not hit then
    return
  end
  local floor = Vector3.new(center.X, hit.Position.Y, center.Z)
  local frame = CFrame.lookAt(floor, floor - ahead)
  local overlap = OverlapParams.new()
  overlap.FilterDescendantsInstances = ignored
  local box = frame * CFrame.new(0, route.Y / 2 + 0.5, 0)
  return frame, #workspace:GetPartBoundsInBox(box, route, overlap)
end
local function site()
  local player = players:GetPlayers()[1]
  local character = player and player.Character
  local root = character and character:FindFirstChild("HumanoidRootPart")
  local from = root and root.CFrame or CFrame.new(0, 5, 0)
  local look = from.LookVector * Vector3.new(1, 0, 1)
  look = look.Magnitude > 0.01 and look.Unit or -Vector3.zAxis
  local best, fewest
  for _, angle in { 0, 25, -25, 55, -55, 90, -90, 180 } do
    local frame, crowd = spot(from.Position, look, angle, { character, crew })
    if frame and (not fewest or crowd < fewest) then
      best, fewest = frame, crowd
    end
    if fewest == 0 then
      break
    end
  end
  if best then
    return best
  end
  local center = from.Position + look * 40 - Vector3.new(0, 3, 0)
  return CFrame.lookAt(center, center - look)
end
local function lane()
  local taken = {}
  for _, model in crew:GetChildren() do
    taken[model:GetAttribute("Lane") or 0] = true
  end
  local free = 1
  while taken[free] do
    free += 1
  end
  return free
end

local handlers = {}
function handlers.place(role, state, x, y, z, yaw)
  if not states[state] then
    return
  end
  local model = crew:FindFirstChild(role)
  local fresh = not model
  model = model or build(role)
  if not model then
    return
  end
  local root = model.HumanoidRootPart
  local height = model.Humanoid.HipHeight + root.Size.Y / 2
  root.CFrame = CFrame.new(x, y + height, z) * CFrame.Angles(0, math.rad(yaw or 0), 0)
  model:SetAttribute("State", state)
  if fresh then
    model.Parent = crew
  end
end
function handlers.step(role, step, attempt)
  if not steps[step] then
    return
  end
  local model = crew:FindFirstChild(role)
  if model then
    model:SetAttribute("Leaving", nil)
  end
  local fresh = not model
  if fresh then
    if #crew:GetChildren() == 0 then
      crew:SetAttribute("Site", site())
    end
    model = build(role)
    if not model then
      return
    end
    model:SetAttribute("Lane", lane())
    model.HumanoidRootPart.CFrame = crew:GetAttribute("Site") * CFrame.new(0, -40, 0)
  end
  model:SetAttribute("Attempt", attempt or 1)
  model:SetAttribute("Size", nil)
  model:SetAttribute("Center", nil)
  model:SetAttribute("Step", step)
  if step ~= "work" then
    model:SetAttribute("Activity", nil)
  end
  if fresh then
    model.Parent = crew
  end
end
function handlers.activity(role, phase)
  if type(role) ~= "string" or not activities[phase] then
    return
  end
  local model = crew:FindFirstChild(role)
  if model and model:GetAttribute("Step") == "work" and not model:GetAttribute("Leaving") then
    model:SetAttribute("Activity", phase)
  end
end
function handlers.post(role, x, y, z, width, depth)
  local model = crew:FindFirstChild(role)
  if not model then
    return
  end
  model:SetAttribute("Size", width and Vector3.new(width, 0, depth))
  model:SetAttribute("Center", Vector3.new(x, y, z))
end
function handlers.leave(role, finish, receiver)
  local model = crew:FindFirstChild(role)
  if not model or model:GetAttribute("Leaving") or not finishes[finish] then
    return
  end
  local exit = os.clock()
  model:SetAttribute("Leaving", exit)
  model:SetAttribute("To", receiver)
  model:SetAttribute("Activity", nil)
  for _, moment in finishes[finish] do
    task.delay(moment[1], function()
      if model:GetAttribute("Leaving") ~= exit then
        return
      end
      if moment[2] then
        model:SetAttribute("Step", moment[2])
      else
        model:Destroy()
      end
    end)
  end
end
function handlers.light(role)
  for _, model in crew:GetChildren() do
    local outline = model:FindFirstChildOfClass("Highlight")
    if outline and model.Name ~= role then
      outline:Destroy()
    elseif not outline and model.Name == role then
      outline = Instance.new("Highlight")
      outline.FillTransparency = 1
      outline.OutlineColor = Color3.fromRGB(230, 232, 238)
      outline.OutlineTransparency = 0.25
      outline.Parent = model
    end
  end
end
function handlers.calm(on)
  crew:SetAttribute("Calm", on)
end
commands.Event:Connect(function(op, ...)
  if handlers[op] and not unsupported then
    handlers[op](...)
  end
end)
