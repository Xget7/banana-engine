-- A client that joined directly reads no teleport data, and sees a second
-- player and a late join arrive.
--! client
--! players A B
--! at 0.5 join Late
--! signals deferred
local Players = game:GetService("Players")
local TeleportService = game:GetService("TeleportService")
local me = Players.LocalPlayer

log("me", me.Name, me.UserId, #Players:GetPlayers())
log("data", tostring(TeleportService:GetLocalPlayerTeleportData()))
log("gui", tostring(TeleportService:GetArrivingTeleportGui()))

task.wait(0.7)
local names = {}
for _, p in Players:GetPlayers() do
  table.insert(names, p.Name)
end
table.sort(names)
log("players", #names, table.concat(names, ","))
log("still me", Players.LocalPlayer == me)
