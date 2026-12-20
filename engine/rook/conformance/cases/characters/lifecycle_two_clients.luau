-- Two players, a late join, a disconnect and the same player rejoining:
-- what the server and its players see, and each character's cleanup.
--! players A B
--! at 0.5 join Late
--! at 1.0 leave A
--! at 1.4 join A
--! signals deferred
local Players = game:GetService("Players")

local function names()
  local list = {}
  for _, p in Players:GetPlayers() do
    table.insert(list, p.Name)
  end
  table.sort(list)
  return table.concat(list, ",")
end

local function state(label)
  local parts = {}
  for _, p in Players:GetPlayers() do
    local c = p.Character
    local head = c and c:FindFirstChild("Head")
    local distance = if head then p:DistanceFromCharacter(head.Position) else "none"
    table.insert(
      parts,
      p.Name .. "=" .. tostring(c ~= nil) .. "/" .. tostring(head ~= nil) .. "/" .. tostring(distance)
    )
  end
  table.sort(parts)
  log(label, #Players:GetPlayers(), names(), table.concat(parts, " "))
end

Players.PlayerAdded:Connect(function(p)
  log("added", p.Name, p.UserId, #Players:GetPlayers(), p.Character == nil)
end)
Players.PlayerRemoving:Connect(function(p, reason)
  log("removing", p.Name, reason.Name, #Players:GetPlayers(), p.Parent == Players)
end)

task.wait(0.3)
state("start")
local firstA = Players.A
task.wait(0.4)
state("late")
task.wait(0.5)
state("left")
log("left gone", Players:FindFirstChild("A") == nil, firstA.Parent == nil)
task.wait(0.5)
state("rejoin")
log("rejoin new", Players:FindFirstChild("A") ~= nil, Players.A ~= firstA, Players.A.UserId)

Players.RespawnTime = 1
local respawns = 0
Players.A.CharacterAdded:Connect(function()
  respawns += 1
end)
local dead = Players.A.Character
dead.Humanoid.Health = 0
task.wait(0.2)
Players.A:LoadCharacter()
task.wait(1.2)
log("manual respawn", respawns, Players.A.Character ~= dead, dead.Parent == nil)
Players.RespawnTime = 5
