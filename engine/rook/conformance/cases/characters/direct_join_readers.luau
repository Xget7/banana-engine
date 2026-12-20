-- A player who joined directly (no teleport) reads no teleport data on the
-- server, and what the readers do before a character exists, with a
-- headless character, and after a respawn.
--! player
local Players = game:GetService("Players")
local TeleportService = game:GetService("TeleportService")
local player = Players:GetPlayers()[1]

local function round(n)
  return math.round(n * 10000) / 10000
end

local function show(value)
  if value == nil then
    return "nil"
  end
  if typeof(value) == "table" then
    local keys = {}
    for key in value do
      table.insert(keys, tostring(key))
    end
    table.sort(keys)
    return "table:" .. table.concat(keys, ",")
  end
  return typeof(value) .. ":" .. tostring(value)
end

local function reader(label, fn)
  local ok, result = pcall(fn)
  if ok then
    log(label, "ok", show(result))
  else
    log(label, "error", (string.gsub(tostring(result), "\n.*", "")))
  end
end

log("at start", player.Name, player.UserId, player.Character == nil, #Players:GetPlayers())
log("no character distance", player:DistanceFromCharacter(Vector3.new(1, 2, 3)))

reader("server teleport data", function()
  return TeleportService:GetLocalPlayerTeleportData()
end)
reader("server arriving gui", function()
  return TeleportService:GetArrivingTeleportGui()
end)
reader("join data", function()
  return player:GetJoinData()
end)
reader("join teleport data", function()
  return player:GetJoinData().TeleportData
end)
reader("join source game", function()
  return player:GetJoinData().SourceGameId
end)
reader("join source place", function()
  return player:GetJoinData().SourcePlaceId
end)
reader("join members", function()
  return player:GetJoinData().Members
end)
reader("join launch data", function()
  return player:GetJoinData().LaunchData
end)
reader("wrong caller", function()
  return player.GetJoinData(workspace)
end)

local character = player.Character or player.CharacterAdded:Wait()
task.wait()
character = player.Character
local head = character:WaitForChild("Head")
log("head", head.Name, head:IsA("BasePart"), tostring(character.Parent))
log("head distance", round(player:DistanceFromCharacter(head.Position)))
log("offset distance", round(player:DistanceFromCharacter(head.Position + Vector3.new(3, 4, 0))))
head.Parent = nil
log(
  "headless",
  player.Character ~= nil,
  character:FindFirstChild("Head") == nil,
  player:DistanceFromCharacter(Vector3.new(1, 2, 3))
)
log(
  "headless parent",
  tostring(character.Parent),
  tostring(workspace:FindFirstChild(character.Name)),
  character:IsDescendantOf(workspace)
)
head.Parent = character
log("restored", round(player:DistanceFromCharacter(head.Position + Vector3.new(0, 3, 4))), tostring(character.Parent))

local old = player.Character
log("before respawn", tostring(old.Parent), old:FindFirstChild("Head") ~= nil)
local added, removed = 0, 0
player.CharacterAdded:Connect(function(c)
  added += 1
  log("added", c.Name, tostring(c.Parent), c == player.Character)
end)
player.CharacterRemoving:Connect(function(c)
  removed += 1
  log("removing", c.Name, c == old, tostring(c.Parent), player.Character == old)
end)
player:LoadCharacter()
task.wait(0.2)
log("respawn", added, removed, player.Character ~= nil, player.Character ~= old, old.Parent == nil)
