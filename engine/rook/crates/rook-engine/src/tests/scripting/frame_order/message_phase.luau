local RunService = game:GetService("RunService")
local LogService = game:GetService("LogService")
-- Every frame signal appends its initial to a tape. A MessageOut handler
-- reads the last signals fired and how many fired since the print.
local signals = { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat", "Stepped" }
if RunService:IsClient() then
    table.insert(signals, 1, "PreRender")
    table.insert(signals, 2, "RenderStepped")
end
local initials = {
    PreRender = "R", RenderStepped = "N", PreAnimation = "A", PreSimulation = "S",
    PostSimulation = "T", Heartbeat = "H", Stepped = "P",
}
local tape, connections = {}, {}
for _, signal in signals do
    table.insert(connections, RunService[signal]:Connect(function()
        table.insert(tape, initials[signal])
    end))
end
local function tail()
    return table.concat(tape, "", math.max(1, #tape - #signals + 1))
end
local function sorted(set)
    local list = {}
    for value in set do table.insert(list, value) end
    table.sort(list)
    return table.concat(list, " ")
end
local serial = 0
local function marker()
    serial += 1
    return "relay-phase-" .. serial .. "-end"
end
-- `emit(text, resume)` prints the text at some point of a frame.
local function sample(label, emit, source)
    source = source or LogService
    local seen, count = {}, 0
    for _ = 1, 6 do
        local text, at = marker(), nil
        local connection = source.MessageOut:Connect(function(message)
            if string.find(message, text, 1, true) then
                count += 1
                seen[(at and #tape - at or "during") .. ":" .. tail()] = true
            end
        end)
        emit(function(how)
            (how or print)(text)
            at = #tape
        end)
        for _ = 1, 3 do RunService.Heartbeat:Wait() end
        connection:Disconnect()
    end
    log(label, "calls", count, sorted(seen))
end
for _ = 1, 4 do RunService.Heartbeat:Wait() end

sample("heartbeat waiter", function(say) say() end)
for _, signal in signals do
    sample(signal .. " handler", function(say) RunService[signal]:Once(function() say() end) end)
end
sample("task.wait", function(say) task.wait() say() end)
sample("task.defer", function(say) task.defer(function() say() end) end)
sample("warn", function(say) say(warn) end)
sample("info", function(say) say(function(text) LogService:Info(text) end) end)
sample("TestService Message", function(say)
    say(function(text) game:GetService("TestService"):Message(text) end)
end)
do
    local ok, logger = pcall(function() return (LogService :: any):GetLogger("RelayPhase") end)
    log("logger", ok)
    if ok then
        sample("logger to itself", function(say) say(function(text) logger:Info(text) end) end, logger)
        sample("logger to service", function(say) say(function(text) logger:Info(text) end) end)
    end
end

-- What a handler does itself.
local function inside(label, act)
    local outer, inner = marker(), marker()
    local calls = {}
    local first = LogService.MessageOut:Connect(function(message)
        if string.find(message, inner, 1, true) then table.insert(calls, "inner") end
        if string.find(message, outer, 1, true) then table.insert(calls, "outer A") end
    end)
    local second = LogService.MessageOut:Connect(function(message)
        if string.find(message, outer, 1, true) then
            table.insert(calls, "outer B")
            act(function() print(inner) table.insert(calls, "printed") end, inner)
        end
    end)
    print(outer)
    for _ = 1, 6 do RunService.Heartbeat:Wait() end
    first:Disconnect()
    second:Disconnect()
    local kept = 0
    for _, entry in LogService:GetLogHistory() do
        if string.find(entry.message, inner, 1, true) then kept += 1 end
    end
    log("handler " .. label, table.concat(calls, " | "), "history", kept)
end
inside("prints", function(say) say() end)
inside("spawns a print", function(say) task.spawn(say) end)
inside("defers a print", function(say) task.defer(say) end)
inside("defers twice", function(say) task.defer(function() task.defer(say) end) end)
inside("delays a print", function(say) task.delay(0, say) end)
inside("waits then prints", function(say) task.wait() say() end)
inside("waits for Heartbeat", function(say) RunService.Heartbeat:Wait() say() end)
inside("errors", function(_, inner) error(inner, 0) end)
inside("fires an event", function(say)
    local event = Instance.new("BindableEvent")
    event.Event:Connect(say)
    event:Fire()
    event:Destroy()
end)

for _, connection in connections do connection:Disconnect() end
