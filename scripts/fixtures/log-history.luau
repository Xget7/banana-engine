local service = game:GetService("LogService")
local isServer = game:GetService("RunService"):IsServer()
local side = if isServer then "server" else "client"
for _, entry in service:GetLogHistory() do
  assert(entry.message ~= "isolated server")
end
service:ClearOutput()
local events = {}
local listener = service.MessageOut:Connect(function(message, level, context)
  table.insert(events, { message, level, context })
end)
print("output")
local root = service:GetLogger("Tests")
local child = root:GetLogger("Isolation")
local hits = 0
local onRoot = root.MessageOut:Connect(function(message)
  assert(message == "isolated " .. side)
  hits += 1
end)
child:Info("isolated {side}", { side = side })
warn("warning")
task.wait(0.1)
listener:Disconnect()
onRoot:Disconnect()
assert(hits == 1 and child == service:GetLogger("Tests"):GetLogger("Isolation"))
local entries = service:GetLogHistory()
assert(#entries == 3)
assert(entries[1].message == "output" and entries[1].context == nil)
assert(entries[2].message == "isolated " .. side and entries[2].context.side == side)
assert(entries[2].logger == "Tests.Isolation")
assert(entries[3].messageType == Enum.MessageType.MessageWarning)
assert(#events == 3 and events[2][3].side == side)
return true
