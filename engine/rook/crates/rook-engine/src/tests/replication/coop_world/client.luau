local Players = game:GetService("Players")
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
local UserInputService = game:GetService("UserInputService")
local CollectionService = game:GetService("CollectionService")

local me = Players.LocalPlayer
local act = ReplicatedStorage:WaitForChild("Act")
local tell = ReplicatedStorage:WaitForChild("Tell")
local report = ReplicatedStorage:WaitForChild("Report")
local ask = ReplicatedStorage:WaitForChild("Ask")
local board = workspace:WaitForChild("Board")

local secrets = 0
local removing = 0
local untagged = 0
local carrying, mover
local watched = {}
local moves = 0
local grabResult

local screen = Instance.new("ScreenGui")
screen.Name = "Hud"
screen.ResetOnSpawn = false
screen.Parent = me:WaitForChild("PlayerGui")
local label = Instance.new("TextLabel")
label.Name = "Objective"
label.AnchorPoint = Vector2.new(0.5, 0)
label.Position = UDim2.new(0.5, 0, 0, 24)
label.Size = UDim2.fromOffset(320, 40)
label.BackgroundColor3 = Color3.fromRGB(24, 30, 36)
label.TextColor3 = Color3.fromRGB(240, 240, 240)
label.TextSize = 20
label.Parent = screen
local button = Instance.new("TextButton")
button.Name = "Grab"
button.AnchorPoint = Vector2.new(0.5, 1)
button.Position = UDim2.new(0.5, 0, 1, -24)
button.Size = UDim2.fromOffset(160, 48)
button.BackgroundColor3 = Color3.fromRGB(255, 176, 60)
button.TextSize = 20
button.Text = "E  Grab"
button.Parent = screen

local function refresh()
  if not workspace:GetAttribute("GateOpen") then
    label.Text = "Hold both plates"
  else
    label.Text = "Crates " .. (workspace:GetAttribute("Delivered") or 0) .. "/2"
  end
  button.Text = carrying and "E  Drop" or "E  Grab"
end
workspace.AttributeChanged:Connect(refresh)
refresh()

local function root()
  local character = me.Character or me.CharacterAdded:Wait()
  return character:WaitForChild("HumanoidRootPart"), character:WaitForChild("Humanoid")
end

local function flat(v)
  return v * Vector3.new(1, 0, 1)
end

local function walk(target)
  local rootPart, humanoid = root()
  local elapsed = 0
  while flat(rootPart.Position - target).Magnitude > 2 and elapsed < 15 do
    humanoid:MoveTo(target)
    elapsed += task.wait(0.1)
  end
  humanoid:MoveTo(rootPart.Position)
  return flat(rootPart.Position - target).Magnitude <= 2.5
end

local function hold(crate, target)
  if mover then
    mover:Destroy()
  end
  mover = Instance.new("BodyPosition")
  mover.Name = "Carry" .. me:GetAttribute("Role")
  mover.P = 25000
  mover.D = 1500
  mover.MaxForce = Vector3.new(1e6, 1e6, 1e6)
  mover.Position = target
  mover.Parent = crate
  carrying = crate
  refresh()
end

local function drop()
  if mover then
    mover:Destroy()
  end
  mover, carrying = nil, nil
  refresh()
end

local function nearest()
  local rootPart = root()
  local best, distance = nil, 14
  for _, crate in CollectionService:GetTagged("Cargo") do
    local d = (crate.Position - rootPart.Position).Magnitude
    if crate:IsDescendantOf(workspace) and d < distance then
      best, distance = crate, d
    end
  end
  return best
end

local function toggle()
  if carrying then
    act:FireServer("release", carrying)
    drop()
    return
  end
  local crate = nearest()
  if crate then
    act:FireServer("grab", crate)
  end
end
button.Activated:Connect(toggle)
UserInputService.InputBegan:Connect(function(input, processed)
  if not processed and input.KeyCode == Enum.KeyCode.E then
    toggle()
  end
end)

local scripted = false
RunService.Heartbeat:Connect(function()
  if scripted or not carrying or not mover then
    return
  end
  if not carrying:IsDescendantOf(workspace) or carrying.Parent ~= workspace then
    drop()
    return
  end
  local rootPart = me.Character and me.Character:FindFirstChild("HumanoidRootPart")
  if rootPart then
    mover.Position = rootPart.Position + rootPart.CFrame.LookVector * 5 + Vector3.new(0, 1, 0)
  end
end)

Players.PlayerRemoving:Connect(function()
  removing += 1
end)
CollectionService:GetInstanceRemovedSignal("Cargo"):Connect(function()
  untagged += 1
end)
ask.OnClientInvoke = function()
  task.wait(1000)
  return true
end

local function count(name)
  local n = 0
  for _, d in workspace:GetDescendants() do
    if d.Name == name then
      n += 1
    end
  end
  return n
end

local function find(name)
  return workspace:FindFirstChild(name, true)
end

local function playerWith(role)
  for _, player in Players:GetPlayers() do
    if player:GetAttribute("Role") == role then
      return player
    end
  end
  return nil
end

local function row(rows, ...)
  local fields = {}
  for i = 1, select("#", ...) do
    fields[i] = tostring((select(i, ...)))
  end
  table.insert(rows, table.concat(fields, " "))
end

local handlers = {}

function handlers.solo(rows, target)
  row(rows, "walked", walk(target))
  row(rows, "decoy", workspace:FindFirstChild("Decoy") ~= nil)
end

function handlers.gate(rows, target)
  row(rows, "walked", walk(target))
end

function handlers.join(rows)
  row(rows, "players", #Players:GetPlayers())
  row(rows, "role", me:GetAttribute("Role"))
  row(rows, "decoy", workspace:FindFirstChild("Decoy") ~= nil)
  row(rows, "stage", board:GetAttribute("Stage"))
  row(rows, "crates", count("Crate1"), count("Crate2"))
  row(rows, "gate", workspace:GetAttribute("GateOpen"), workspace.Gate.CanCollide)
  local bodies = 0
  for _, player in Players:GetPlayers() do
    if player.Character and player.Character:FindFirstChild("HumanoidRootPart") then
      bodies += 1
    end
  end
  row(rows, "characters", bodies)
end

function handlers.mark(rows)
  local role = me:GetAttribute("Role")
  board:SetAttribute("Mark", role)
  board.Transparency = role == "A" and 0.25 or 0.5
  local p = Instance.new("Part")
  p.Name = "LocalOnly"
  p.Anchored = true
  p.Position = Vector3.new(0, 50, 0)
  p:SetAttribute("Role", role)
  p.Parent = workspace
  row(rows, "marked", board:GetAttribute("Mark"))
end

function handlers.isolation(rows)
  row(rows, "secrets", secrets)
  local guis = 0
  for _, player in Players:GetPlayers() do
    local gui = player:FindFirstChild("PlayerGui")
    if gui and gui:FindFirstChild("SecretGui") then
      guis += 1
    end
  end
  row(rows, "secret guis", guis)
  row(rows, "mark", board:GetAttribute("Mark"), board.Transparency)
  row(rows, "local parts", count("LocalOnly"), workspace.LocalOnly:GetAttribute("Role"))
end

function handlers.through(rows)
  local side = me:GetAttribute("Role") == "A" and -1 or 1
  row(rows, "gate", workspace:GetAttribute("GateOpen"), workspace.Gate.CanCollide)
  row(
    rows,
    "walked",
    walk(Vector3.new(side * 3, 0, 0)),
    walk(Vector3.new(side * 3, 0, -12)),
    walk(Vector3.new(side * 6, 0, -15))
  )
end

function handlers.approach(rows, target)
  row(rows, "walked", walk(target + Vector3.new(0, 0, 6)))
end

function handlers.take(rows, crate)
  grabResult = nil
  act:FireServer("grab", crate)
  local elapsed = 0
  while not grabResult and elapsed < 5 do
    elapsed += task.wait()
  end
  row(rows, crate.Name, grabResult)
end

function handlers.pull(rows, crate, target)
  hold(crate, target)
  row(rows, crate.Name, "pulling")
end

function handlers.steal(rows, crate, target)
  local thief = Instance.new("BodyPosition")
  thief.Name = "Thief"
  thief.P = 25000
  thief.D = 1500
  thief.MaxForce = Vector3.new(1e6, 1e6, 1e6)
  thief.Position = target
  thief.Parent = crate
  row(rows, crate.Name, "stealing")
end

function handlers.held(rows, goals)
  for _, name in { "Crate1", "Crate2" } do
    row(rows, name, (find(name).Position - goals[name]).Magnitude < 1.5)
  end
end

function handlers.watch(rows)
  watched = { Crate1 = find("Crate1"), Crate2 = find("Crate2"), Board = board }
  watched.Crate1:SetAttribute("Kept", me:GetAttribute("Role"))
  watched.Crate1.AncestryChanged:Connect(function()
    moves += 1
  end)
  row(rows, "watching", count("Crate1"), count("Crate2"))
end

function handlers.drop(rows)
  drop()
  local thief = find("Thief")
  if thief then
    thief:Destroy()
  end
  row(rows, "dropped")
end

function handlers.bundle(rows)
  row(rows, "crates", count("Crate1"), count("Crate2"))
  local cargo = workspace:FindFirstChild("Cargo")
  row(rows, "cargo", cargo and #cargo:GetChildren())
  row(
    rows,
    "same",
    cargo and cargo:FindFirstChild("Crate1") == watched.Crate1,
    cargo and cargo:FindFirstChild("Crate2") == watched.Crate2
  )
  row(rows, "parent", watched.Crate1.Parent and watched.Crate1.Parent.Name)
  row(rows, "primary", cargo and cargo.PrimaryPart == watched.Crate1)
  row(rows, "kept", cargo and cargo.Crate1:GetAttribute("Kept"))
  row(rows, "link", workspace.Link.Value == watched.Crate1)
  row(rows, "moves", moves)
  row(rows, "untagged", untagged)
  row(rows, "board", workspace.Board == watched.Board)
end

function handlers.destroy(rows)
  row(rows, "crates", count("Crate1"), count("Crate2"))
  row(rows, "handle", watched.Crate1.Parent, watched.Crate2.Parent and watched.Crate2.Parent.Name)
  row(rows, "link", workspace.Link.Value == nil)
  row(rows, "tagged", #CollectionService:GetTagged("Cargo"), untagged)
end

function handlers.leave(rows)
  if me:GetAttribute("Role") == "B" then
    pcall(function()
      local studio = game:GetService("StudioTestService")
      if studio:CanLeaveTest() then
        studio:LeaveTest()
      end
    end)
    return
  end
  row(rows, "players", #Players:GetPlayers(), removing)
  row(rows, "leaver", playerWith("B") ~= nil)
  local bodies = 0
  for _, d in workspace:GetDescendants() do
    if d:IsA("Humanoid") then
      bodies += 1
    end
  end
  row(rows, "characters", bodies)
  row(rows, "fell", find("Crate2").Position.Y < 4)
end

function handlers.rejoin(rows)
  row(rows, "secrets", secrets)
  row(rows, "players", #Players:GetPlayers(), playerWith("B") ~= nil)
  row(rows, "mark", board:GetAttribute("Mark"))
  row(rows, "local parts", count("LocalOnly"))
  row(rows, "cargo", #workspace.Cargo:GetChildren())
  row(rows, "link", workspace.Link.Value == nil)
end

function handlers.moved(rows, crate, target)
  row(rows, "near", (crate.Position - target).Magnitude < 0.05)
end
handlers.home = handlers.moved

tell.OnClientEvent:Connect(function(command, ...)
  if command == "secret" then
    secrets += 1
  elseif command == "won" then
    label.Text = "Delivered"
    drop()
  elseif command == "grab" then
    local result, crate = ...
    grabResult = result
    if result == "granted" and not scripted and crate then
      hold(crate, crate.Position)
    end
  elseif command == "localpart" then
    scripted = true
    report:FireServer("localpart", workspace:FindFirstChild("LocalOnly"), board)
  elseif handlers[command] then
    scripted = true
    local rows = {}
    local ok, err = pcall(handlers[command], rows, ...)
    if not ok then
      row(rows, "ABORT", err)
    end
    report:FireServer(command, rows)
  end
end)

report:FireServer("ready")
