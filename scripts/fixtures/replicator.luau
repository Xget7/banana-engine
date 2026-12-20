local client = game:GetService("RunService"):IsClient()
local players = game:GetService("Players")
local joined = players:GetPlayers()
assert(#joined == 1, "expected one connection")
local network = game:GetService(client and "NetworkClient" or "NetworkServer")
local count = 0
for _, connection in network:GetChildren() do
  if connection:IsA("NetworkReplicator") then
    count += 1
    assert(
      connection.ClassName == (client and "ClientReplicator" or "ServerReplicator"),
      "wrong connection type"
    )
    assert(connection:GetPlayer() == joined[1], "wrong player")
    if client then
      assert(connection:GetPlayer() == players.LocalPlayer, "foreign player")
    end
  end
end
assert(count == 1, "connection count " .. count)
return true
