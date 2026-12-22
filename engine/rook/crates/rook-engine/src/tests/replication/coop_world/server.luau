local Players = game:GetService("Players")
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local ServerStorage = game:GetService("ServerStorage")
local CollectionService = game:GetService("CollectionService")

local GRAB_RANGE = 14
local PLATE_RANGE = 4
local ZONE = Vector3.new(0, 0, -32)
local CRATES = { Crate1 = Vector3.new(-6, 1.5, -20), Crate2 = Vector3.new(6, 1.5, -20) }

local function part(name, size, position, color, parent)
  local p = Instance.new("Part")
  p.Name = name
  p.Anchored = true
  p.Size = size
  p.Position = position
  p.Color = color
  p.TopSurface = Enum.SurfaceType.Smooth
  p.BottomSurface = Enum.SurfaceType.Smooth
  p.Parent = parent or workspace
  return p
end

local function remote(class, name)
  local r = Instance.new(class)
  r.Name = name
  r.Parent = ReplicatedStorage
  return r
end

local stone = Color3.fromRGB(74, 84, 99)
local amber = Color3.fromRGB(255, 176, 60)
part("Floor", Vector3.new(80, 1, 80), Vector3.new(0, -0.5, -8), Color3.fromRGB(46, 58, 66))
part("WallLeft", Vector3.new(34, 10, 1), Vector3.new(-23, 5, -6), stone)
part("WallRight", Vector3.new(34, 10, 1), Vector3.new(23, 5, -6), stone)
local gate = part("Gate", Vector3.new(12, 10, 1), Vector3.new(0, 5, -6), amber)
local plates = {
  A = part("PlateA", Vector3.new(5, 0.2, 5), Vector3.new(-8, 0.1, 4), Color3.fromRGB(80, 170, 255)),
  B = part("PlateB", Vector3.new(5, 0.2, 5), Vector3.new(8, 0.1, 4), Color3.fromRGB(255, 110, 120)),
}
part("Zone", Vector3.new(16, 0.2, 8), ZONE + Vector3.new(0, 0.1, 0), Color3.fromRGB(90, 200, 130))
local board = part("Board", Vector3.new(8, 4, 0.5), Vector3.new(0, 7, -38), stone)
local decoy = part("Decoy", Vector3.new(2, 2, 2), Vector3.new(30, 1, 20), stone)
local spawnPad = Instance.new("SpawnLocation")
spawnPad.Name = "Spawn"
spawnPad.Duration = 0
spawnPad.Anchored = true
spawnPad.Size = Vector3.new(10, 0.2, 6)
spawnPad.Position = Vector3.new(0, 0.1, 16)
spawnPad.Parent = workspace
local link = Instance.new("ObjectValue")
link.Name = "Link"
link.Parent = workspace

local act = remote("RemoteEvent", "Act")
local tell = remote("RemoteEvent", "Tell")
local report = remote("RemoteEvent", "Report")
local ask = remote("RemoteFunction", "Ask")

local crates = {}
local holders = {}
local roles = {}
local ready = {}
local left = {}
local joined = 0
local delivered = 0

local function rootOf(player)
  return player.Character and player.Character:FindFirstChild("HumanoidRootPart")
end

local function makeCrates()
  for name, position in CRATES do
    if crates[name] then
      crates[name]:Destroy()
    end
    local crate = part(name, Vector3.new(3, 3, 3), position, amber)
    crate.Anchored = false
    CollectionService:AddTag(crate, "Cargo")
    crates[name] = crate
  end
  link.Value = crates.Crate1
end

local function setGate(open)
  gate.CanCollide = not open
  gate.Transparency = open and 0.8 or 0
  workspace:SetAttribute("GateOpen", open)
end

local function pressed(plate)
  for _, player in Players:GetPlayers() do
    local root = rootOf(player)
    if
      root and ((root.Position - plate.Position) * Vector3.new(1, 0, 1)).Magnitude < PLATE_RANGE
    then
      return true
    end
  end
  return false
end

local function grab(player, crate)
  local root = rootOf(player)
  if not root or typeof(crate) ~= "Instance" or crates[crate.Name] ~= crate then
    return "invalid"
  end
  if holders[crate] then
    return "held"
  end
  if (root.Position - crate.Position).Magnitude > GRAB_RANGE then
    return "far"
  end
  holders[crate] = player
  crate:SetNetworkOwner(player)
  return "granted"
end

local function release(crate)
  holders[crate] = nil
  if crate:IsDescendantOf(workspace) and not crate.Anchored then
    crate:SetNetworkOwnershipAuto()
  end
end

local function bundle(list)
  local cargo = Instance.new("Model")
  cargo.Name = "Cargo"
  for _, crate in list do
    crate.Parent = cargo
  end
  cargo.PrimaryPart = list[1]
  cargo.Parent = workspace
  return cargo
end

local function waitFor(check, timeout)
  local elapsed = 0
  while not check() do
    if elapsed > timeout then
      return false
    end
    elapsed += task.wait()
  end
  return true
end

makeCrates()
setGate(false)

local trace = {}
local function log(phase, side, key, ...)
  local fields = { phase, side, key }
  for i = 1, select("#", ...) do
    table.insert(fields, tostring((select(i, ...))))
  end
  table.insert(trace, table.concat(fields, " "))
end

local answers = {}
report.OnServerEvent:Connect(function(player, phase, rows, extra)
  local role = roles[player]
  if phase == "ready" then
    ready[role] = true
    return
  end
  answers[phase .. role] = { rows = rows, extra = extra }
end)

act.OnServerEvent:Connect(function(player, action, crate)
  if action == "grab" then
    tell:FireClient(player, "grab", grab(player, crate), crate)
  elseif action == "release" and typeof(crate) == "Instance" and holders[crate] == player then
    release(crate)
  end
end)

local function join(player)
  if roles[player] then
    return
  end
  joined += 1
  local role = string.char(64 + joined)
  roles[player] = role
  player:SetAttribute("Role", role)
end
Players.PlayerAdded:Connect(join)
Players.PlayerRemoving:Connect(function(player)
  left[roles[player]] = (left[roles[player]] or 0) + 1
  for crate, holder in holders do
    if holder == player then
      release(crate)
    end
  end
end)
for _, player in Players:GetPlayers() do
  join(player)
end

local function byRole(role)
  for player, r in roles do
    if r == role and player.Parent == Players then
      return player
    end
  end
  return nil
end

local function send(phase, list, ...)
  for _, role in list do
    answers[phase .. role] = nil
    tell:FireClient(byRole(role), phase, ...)
  end
end

local function collect(phase, list)
  for _, role in list do
    local key = phase .. role
    waitFor(function()
      return answers[key] ~= nil
    end, 20)
    local answer = answers[key]
    if not answer then
      log(phase, role, "timeout")
      continue
    end
    for _, row in answer.rows do
      log(phase, role, row)
    end
  end
end

local function exchange(phase, list, ...)
  send(phase, list, ...)
  collect(phase, list)
end

local function near(a, b, limit)
  return (a - b).Magnitude < limit
end

local function autoplay(studio)
  local function host(request, inStudio)
    ServerStorage:SetAttribute("HostRequest", request)
    if studio then
      inStudio()
    end
  end

  waitFor(function()
    return ready.A
  end, 30)
  decoy:Destroy()
  board:SetAttribute("Stage", "before join")
  exchange("solo", { "A" }, plates.A.Position)
  log("solo", "server", "plates", pressed(plates.A), pressed(plates.B))
  log(
    "solo",
    "server",
    "opened",
    waitFor(function()
      return workspace:GetAttribute("GateOpen")
    end, 1)
  )

  host("join", function()
    studio:AddPlayers(1)
  end)
  log("join", "server", "arrived", waitFor(function()
    return ready.B
  end, 60) == true)
  ServerStorage:SetAttribute("HostRequest", nil)
  log("join", "server", "players", #Players:GetPlayers())
  exchange("join", { "A", "B" })

  local gui = Instance.new("ScreenGui")
  gui.Name = "SecretGui"
  gui.ResetOnSpawn = false
  gui.Parent = byRole("A").PlayerGui
  tell:FireClient(byRole("A"), "secret")
  task.wait(0.5)
  exchange("mark", { "A", "B" })
  task.wait(0.5)
  exchange("isolation", { "A", "B" })
  log("isolation", "server", "mark", board:GetAttribute("Mark"), board.Transparency)
  log("isolation", "server", "localpart", workspace:FindFirstChild("LocalOnly") ~= nil)
  send("localpart", { "A", "B" })
  for _, role in { "A", "B" } do
    waitFor(function()
      return answers["localpart" .. role]
    end, 5)
    local answer = answers["localpart" .. role]
    log(
      "isolation",
      "server",
      "argument",
      role,
      answer and answer.rows,
      answer and answer.extra == board
    )
  end

  log("gate", "server", "far", grab(byRole("A"), crates.Crate1))
  exchange("gate", { "B" }, plates.B.Position)
  log(
    "gate",
    "server",
    "opened",
    waitFor(function()
      return workspace:GetAttribute("GateOpen")
    end, 5)
  )
  task.wait(0.3)
  exchange("through", { "A", "B" })
  for _, role in { "A", "B" } do
    log("gate", "server", "passed", role, rootOf(byRole(role)).Position.Z < -8)
  end

  exchange("take", { "A" }, crates.Crate1)
  exchange("take", { "B" }, crates.Crate1)
  exchange("take", { "B" }, crates.Crate2)
  local goals = { Crate1 = Vector3.new(-6, 8, -28), Crate2 = Vector3.new(6, 8, -28) }
  for _, name in { "Crate1", "Crate2" } do
    local owner = crates[name]:GetNetworkOwner()
    log("own", "server", name, owner and roles[owner], crates[name]:GetNetworkOwnershipAuto())
  end
  send("pull", { "A" }, crates.Crate1, goals.Crate1)
  collect("pull", { "A" })
  send("pull", { "B" }, crates.Crate2, goals.Crate2)
  collect("pull", { "B" })
  send("steal", { "B" }, crates.Crate1, Vector3.new(20, 8, -12))
  collect("steal", { "B" })
  task.wait(2.5)
  for _, name in { "Crate1", "Crate2" } do
    log("own", "server", name .. " held", near(crates[name].Position, goals[name], 1.5))
  end
  exchange("held", { "A", "B" }, goals)

  exchange("watch", { "A", "B" })
  exchange("drop", { "A", "B" })
  for _, crate in crates do
    release(crate)
  end
  local cargo = bundle({ crates.Crate1, crates.Crate2 })
  task.wait(1)
  log("bundle", "server", "count", #cargo:GetChildren())
  exchange("bundle", { "A", "B" })

  exchange("take", { "B" }, crates.Crate2)
  exchange("pull", { "B" }, crates.Crate2, goals.Crate2)
  crates.Crate1:Destroy()
  task.wait(1)
  exchange("destroy", { "A", "B" })

  local finished, answered = false, nil
  task.spawn(function()
    answered = pcall(function()
      return ask:InvokeClient(byRole("B"))
    end)
    finished = true
  end)
  task.wait(1)
  log("leave", "server", "held", near(crates.Crate2.Position, goals.Crate2, 1.5))
  send("leave", { "B" })
  host("leave B", function() end)
  log(
    "leave",
    "server",
    "gone",
    waitFor(function()
      return left.B == 1
    end, 30)
  )
  ServerStorage:SetAttribute("HostRequest", nil)
  task.wait(2)
  local owner = crates.Crate2:GetNetworkOwner()
  log("leave", "server", "owner is leaver", owner ~= nil and roles[owner] == "B")
  log("leave", "server", "fell", crates.Crate2.Position.Y < 4)
  log("leave", "server", "invoke", finished, answered)
  exchange("leave", { "A" })

  host("join", function()
    studio:AddPlayers(1)
  end)
  log("rejoin", "server", "arrived", waitFor(function()
    return ready.C
  end, 60) == true)
  ServerStorage:SetAttribute("HostRequest", nil)
  log("rejoin", "server", "players", #Players:GetPlayers(), left.B)
  exchange("join", { "C" })
  exchange("rejoin", { "A", "C" })

  exchange("approach", { "A" }, crates.Crate2.Position)
  exchange("take", { "A" }, crates.Crate2)
  exchange("pull", { "A" }, crates.Crate2, goals.Crate2)
  task.wait(3)
  local home = crates.Crate2.CFrame
  crates.Crate2.Anchored = true
  task.wait(0.5)
  crates.Crate2.CFrame = home + Vector3.new(0, 0, 10)
  task.wait(0.5)
  exchange("moved", { "A", "C" }, crates.Crate2, crates.Crate2.Position)
  crates.Crate2.CFrame = home
  task.wait(0.5)
  exchange("home", { "A", "C" }, crates.Crate2, home.Position)

  log("end", "server", "done")
  local text = table.concat(trace, "\n")
  ServerStorage:SetAttribute("Trace", text)
  print(text)
  if studio then
    studio:EndTest(text)
  end
end

RunService.Heartbeat:Connect(function()
  if not workspace:GetAttribute("GateOpen") and pressed(plates.A) and pressed(plates.B) then
    setGate(true)
  end
end)

local studio
pcall(function()
  local service = game:GetService("StudioTestService")
  if service:GetTestArgs() == "multi12" then
    studio = service
  end
end)

if studio or ServerStorage:GetAttribute("Autoplay") then
  local ok, err = xpcall(autoplay, debug.traceback, studio)
  if not ok then
    log("end", "server", "ABORT", err)
    local text = table.concat(trace, "\n")
    ServerStorage:SetAttribute("Trace", text)
    print(text)
    if studio then
      studio:EndTest(text)
    end
  end
  return
end

while true do
  task.wait(0.25)
  local inside = {}
  for _, name in { "Crate1", "Crate2" } do
    local crate = crates[name]
    local offset = crate.Position - ZONE
    if math.abs(offset.X) < 8 and math.abs(offset.Z) < 4 and crate.Parent == workspace then
      table.insert(inside, crate)
    end
  end
  workspace:SetAttribute("Delivered", #inside)
  if #inside == 2 then
    for _, crate in inside do
      release(crate)
    end
    local cargo = bundle(inside)
    delivered += 1
    workspace:SetAttribute("Runs", delivered)
    tell:FireAllClients("won", delivered)
    task.wait(5)
    cargo:Destroy()
    crates = {}
    makeCrates()
    setGate(false)
    for _, player in Players:GetPlayers() do
      player:LoadCharacter()
    end
  end
end
