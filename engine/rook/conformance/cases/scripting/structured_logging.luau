-- Observe only this case's messages and leave existing history intact.
local service = game:GetService("LogService")
local root = service:GetLogger("RookConformance")
local child = root:GetLogger("Child")
local prefix = "RookLogProbe "
log("identity", child.Name, child.FullPath, root:GetLogger("Child") == child)
local events = {}
local listeners = {}
for _, pair in {{"service", service}, {"root", root}, {"child", child}} do
    local listener = pair[2].MessageOut:Connect(function(text, level, context)
        if string.sub(text, 1, #prefix) == prefix then
            table.insert(events, pair[1] .. " " .. level.Name .. " " .. tostring(context and context.amount))
        end
    end)
    table.insert(listeners, listener)
end
local context = {amount = 4, [1] = "numeric", ["1"] = "string"}
child:Info(prefix .. "{{{amount}}} {1}", context)
context.amount = 7
task.wait()
for _, listener in listeners do listener:Disconnect() end
log("events", table.concat(events, ","))
for _, entry in service:GetLogHistory() do
    if string.sub(entry.message, 1, #prefix) == prefix then
        log("history", entry.message, entry.messageType, typeof(entry.timestamp), entry.logger, entry.context and entry.context.amount)
    end
end
for _, name in {"", "a.b", "a\nb"} do
    local ok = pcall(function() root:GetLogger(name) end)
    log("invalid name", ok)
end
