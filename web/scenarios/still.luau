-- Measures how much a character standing still moves, empty-handed and then holding a tool: the root's travel step to
-- step, its height range, its turn and tilt, and the humanoid states it passes through. On Roblox a standing character
-- with nobody touching a key holds its place.
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")

if RunService:IsServer() then
  -- A place without a spawn (Clearview) drops the character from the origin: stand it on the ground the way the
  -- Clearview player does, at the same spot.
  if not workspace:FindFirstChildWhichIsA("SpawnLocation", true) then
    local hit = workspace:Raycast(Vector3.new(320, 900, 2500), Vector3.new(0, -830, 0))
    if hit then
      local spawn = Instance.new("SpawnLocation")
      spawn.Anchored = true
      spawn.Size = Vector3.new(10, 0.24, 10)
      spawn.CFrame = CFrame.new(hit.Position + Vector3.new(0, 0.1, 0))
      spawn.Neutral = true
      spawn.Duration = 0
      spawn.Parent = workspace
      for _, player in Players:GetPlayers() do
        player:LoadCharacter()
      end
    end
  end
  local function give(player)
    local tool = Instance.new("Tool")
    tool.Name = "Still"
    local handle = Instance.new("Part")
    handle.Name = "Handle"
    handle.Size = Vector3.new(1, 1, 1.6)
    handle.Color = Color3.fromRGB(255, 221, 25)
    handle.Parent = tool
    tool.Parent = player:WaitForChild("Backpack")
  end
  for _, player in Players:GetPlayers() do
    player.CharacterAdded:Connect(function()
      task.wait()
      give(player)
    end)
    if player.Character then
      give(player)
    end
  end
  return
end

local player = Players.LocalPlayer

local function round(x)
  return math.floor(x * 10000 + 0.5) / 10000
end

-- Settle first: the spawn drop, a respawn and the landing are not standing still.
local character, humanoid, root
local grounded = 0
while grounded < 2 do
  local dt = task.wait(0.1)
  local now = player.Character
  local h = now and now:FindFirstChildOfClass("Humanoid")
  local r = now and now:FindFirstChild("HumanoidRootPart")
  if
    now ~= character
    or not h
    or not r
    or h.Health <= 0
    or h.FloorMaterial == Enum.Material.Air
  then
    character, humanoid, root, grounded = now, h, r, 0
  else
    grounded += dt
  end
end

local function measure(label, seconds)
  print(
    "STILL client",
    label,
    "state",
    humanoid:GetState().Name,
    "floor",
    humanoid.FloorMaterial.Name,
    "at",
    root.Position
  )
  local states = {}
  local changed = humanoid.StateChanged:Connect(function(_, new)
    states[#states + 1] = new.Name
  end)
  local steps, worstStep, worstTurn, worstTilt, worstSpeed, worstSpin = 0, 0, 0, 0, 0, 0
  local start = root.Position
  local low, high = start.Y, start.Y
  local last, lastLook = start, root.CFrame.LookVector
  local limbs, worstLimb, worstLimbName, pops = {}, 0, "", {}
  for _, part in character:GetDescendants() do
    if part:IsA("BasePart") and part ~= root then
      limbs[part] = root.CFrame:PointToObjectSpace(part.Position)
    end
  end
  local beat = RunService.Heartbeat:Connect(function()
    local p, cf = root.Position, root.CFrame
    steps += 1
    for part, was in limbs do
      if steps == 1 then
        limbs[part] = cf:PointToObjectSpace(part.Position)
        continue
      end
      local now = cf:PointToObjectSpace(part.Position)
      local moved = (now - was).Magnitude
      if moved > worstLimb then
        worstLimb, worstLimbName = moved, part.Name
      end
      if moved > 0.1 and #pops < 12 then
        local tracks = {}
        local animator = humanoid:FindFirstChildOfClass("Animator")
        for _, track in animator and animator:GetPlayingAnimationTracks() or {} do
          tracks[#tracks + 1] = track.Name
            .. "@"
            .. round(track.TimePosition)
            .. "w"
            .. round(track.WeightCurrent)
        end
        pops[#pops + 1] = steps
          .. ":"
          .. part.Name
          .. "="
          .. round(moved)
          .. "["
          .. table.concat(tracks, ",")
          .. "]"
      end
      limbs[part] = now
    end
    worstStep = math.max(worstStep, (p - last).Magnitude)
    worstTurn =
      math.max(worstTurn, math.deg(math.acos(math.clamp(cf.LookVector:Dot(lastLook), -1, 1))))
    worstTilt = math.max(worstTilt, math.deg(math.acos(math.clamp(cf.UpVector.Y, -1, 1))))
    worstSpeed = math.max(worstSpeed, root.AssemblyLinearVelocity.Magnitude)
    worstSpin = math.max(worstSpin, root.AssemblyAngularVelocity.Magnitude)
    low, high = math.min(low, p.Y), math.max(high, p.Y)
    last, lastLook = p, cf.LookVector
  end)
  task.wait(seconds or 4)
  beat:Disconnect()
  changed:Disconnect()
  local drift = Vector3.new(last.X - start.X, 0, last.Z - start.Z).Magnitude
  print(
    "STILL client",
    label,
    "steps",
    steps,
    "worst step",
    round(worstStep),
    "worst turn",
    round(worstTurn),
    "height range",
    round(high - low)
  )
  print(
    "STILL client",
    label,
    "drift",
    round(drift),
    "tilt",
    round(worstTilt),
    "speed",
    round(worstSpeed),
    "spin",
    round(worstSpin)
  )
  print("STILL client", label, "states", #states, table.concat(states, " "))
  print("STILL client", label, "worst limb", round(worstLimb), worstLimbName)
  print("STILL client", label, "pops", #pops, table.concat(pops, " "))
  return worstStep < 0.001 and worstTurn < 0.05 and high - low < 0.002 and #states == 0
end

local function floorOf()
  local params = RaycastParams.new()
  params.FilterDescendantsInstances = { character }
  params.FilterType = Enum.RaycastFilterType.Exclude
  local hit = workspace:Raycast(root.Position, Vector3.new(0, -8, 0), params)
  if hit then
    local part = hit.Instance
    return part.ClassName
      .. " "
      .. part.Name
      .. " "
      .. hit.Material.Name
      .. " "
      .. (part:IsA("MeshPart") and part.CollisionFidelity.Name or "")
      .. " size "
      .. tostring(part.Size)
  end
  return "none"
end

local empty = measure("empty")
print("STILL client empty on", floorOf())
local tool = player:WaitForChild("Backpack"):WaitForChild("Still", 5)
local holding = false
if tool then
  humanoid:EquipTool(tool)
  task.wait(1)
  holding = measure("holding")
else
  print("STILL client no tool to hold")
end
-- The place's own ground beside the pad, if there is any.
local ground = true
local pad = workspace:FindFirstChildWhichIsA("SpawnLocation", true)
if pad and pad.Size.X == 10 and pad.Size.Y < 0.3 then
  for i, offset in { Vector3.new(14, 0, 0), Vector3.new(-14, 0, 6), Vector3.new(0, 0, -16) } do
    local params = RaycastParams.new()
    params.FilterDescendantsInstances = { character }
    params.FilterType = Enum.RaycastFilterType.Exclude
    local hit = workspace:Raycast(
      pad.Position + offset + Vector3.new(0, 30, 0),
      Vector3.new(0, -60, 0),
      params
    )
    if hit then
      character:PivotTo(
        CFrame.new(hit.Position + Vector3.new(0, humanoid.HipHeight + root.Size.Y / 2 + 0.2, 0))
      )
      task.wait(1.5)
      local ok = measure("ground" .. i)
      print("STILL client ground" .. i, "on", floorOf())
      ground = ground and ok
    end
  end
end
-- Floors that collide through saved shapes (MeshParts and unions) near the pad: the city's curbs, sidewalks and props.
local floors = true
if pad and pad.Size.X == 10 and pad.Size.Y < 0.3 then
  local params = RaycastParams.new()
  params.FilterDescendantsInstances = { character }
  params.FilterType = Enum.RaycastFilterType.Exclude
  local spots, seen = {}, {}
  for _, part in workspace:GetDescendants() do
    if #spots >= 8 then
      break
    end
    if
      (part:IsA("MeshPart") or part:IsA("UnionOperation"))
      and part.CanCollide
      and not seen[part:IsA("MeshPart") and part.MeshId or part]
      and math.min(part.Size.X, part.Size.Z) >= 2.5
      and (part.Position - pad.Position).Magnitude < 400
    then
      local hit = workspace:Raycast(
        part.Position + Vector3.new(0, part.Size.Y / 2 + 20, 0),
        Vector3.new(0, -40, 0),
        params
      )
      if hit and hit.Instance == part and hit.Normal.Y > 0.95 then
        seen[part:IsA("MeshPart") and part.MeshId or part] = true
        spots[#spots + 1] = { part = part, at = hit.Position }
      end
    end
  end
  for i, spot in spots do
    character:PivotTo(
      CFrame.new(spot.at + Vector3.new(0, humanoid.HipHeight + root.Size.Y / 2 + 0.2, 0))
    )
    task.wait(1.5)
    local ok = measure("floor" .. i, 3)
    print(
      "STILL client floor" .. i,
      "on",
      floorOf(),
      "fidelity",
      spot.part:IsA("MeshPart") and spot.part.CollisionFidelity.Name or "union"
    )
    floors = floors and ok
  end
  print("STILL client floors", #spots)
end
print(
  "STILL client ok",
  empty and holding and ground and floors,
  "floors",
  floors,
  "empty",
  empty,
  "holding",
  holding,
  "ground",
  ground
)
