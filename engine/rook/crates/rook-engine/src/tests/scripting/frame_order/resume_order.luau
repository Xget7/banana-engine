local RunService = game:GetService("RunService")
for _ = 1, 4 do RunService.Heartbeat:Wait() end
-- Two threads due together, where the first defers.
local function pair(label, schedule)
    local seen = {}
    for _ = 1, 6 do
        local order = {}
        local connection = RunService.Heartbeat:Connect(function() table.insert(order, "H") end)
        RunService.PreSimulation:Wait()
        schedule(function()
            table.insert(order, "1")
            task.defer(function() table.insert(order, "1d") end)
        end)
        schedule(function()
            table.insert(order, "2")
            task.defer(function() table.insert(order, "2d") end)
        end)
        for _ = 1, 5 do RunService.PreSimulation:Wait() end
        connection:Disconnect()
        local text = string.gsub(table.concat(order, " "), "^[H ]+", "")
        text = string.gsub(text, "[H ]+$", "")
        seen[text] = true
    end
    local list = {}
    for value in seen do table.insert(list, value) end
    table.sort(list)
    log(label, table.concat(list, " / "))
end
pair("task.delay", function(run) task.delay(0, run) end)
pair("task.wait", function(run) task.spawn(function() task.wait() run() end) end)
pair("legacy delay", function(run) delay(0, run) end)
pair("legacy spawn", function(run) spawn(run) end)
pair("legacy wait", function(run) task.spawn(function() wait() run() end) end)
pair("task.defer", function(run) task.defer(run) end)

-- task.wait called inside a frame signal: the signals that fire before it resumes.
local initials = { Stepped = "P", PreAnimation = "A", PreSimulation = "S", PostSimulation = "T", Heartbeat = "H" }
local tape, connections = {}, {}
for signal, initial in initials do
    table.insert(connections, RunService[signal]:Connect(function() table.insert(tape, initial) end))
end
for _, signal in { "PreAnimation", "Stepped", "PreSimulation", "PostSimulation", "Heartbeat" } do
    local seen = {}
    for _ = 1, 6 do
        local between
        RunService[signal]:Once(function()
            local at = #tape
            task.wait()
            between = table.concat(tape, "", at + 1)
        end)
        for _ = 1, 4 do RunService.Heartbeat:Wait() end
        seen[tostring(between)] = true
    end
    local list = {}
    for value in seen do table.insert(list, value) end
    table.sort(list)
    log("task.wait in " .. signal, table.concat(list, " / "))
end
for _, connection in connections do connection:Disconnect() end

local function masked(text) return (string.gsub(tostring(text), "^[^:]+:%d+: ", "<script>: ")) end
for _, signal in { "RenderStepped", "PreRender" } do
    for _, method in { "Connect", "Once", "ConnectParallel" } do
        local ok, result = pcall(function()
            return (RunService :: any)[signal][method](RunService[signal], function() end)
        end)
        log(signal, method, ok, if ok then typeof(result) else masked(result))
        if ok then result:Disconnect() end
    end
    local finished, ok, err = false, nil, nil
    local thread = task.spawn(function()
        ok, err = pcall(function() RunService[signal]:Wait() end)
        finished = true
    end)
    for _ = 1, 4 do RunService.Heartbeat:Wait() end
    log(signal, "Wait", "returned", finished, tostring(ok), if err then masked(err) else "")
    if not finished then pcall(task.cancel, thread) end
end
