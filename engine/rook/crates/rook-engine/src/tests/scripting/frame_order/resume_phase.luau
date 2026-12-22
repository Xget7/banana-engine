local RunService = game:GetService("RunService")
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
    local from = math.max(1, #tape - #signals + 1)
    return table.concat(tape, "", from)
end
local function sample(label, waiter)
    local seen = {}
    for _ = 1, 8 do
        waiter()
        seen[tail()] = true
    end
    local tails = {}
    for value in seen do table.insert(tails, value) end
    table.sort(tails)
    log(label, table.concat(tails, " "))
end
for _ = 1, 4 do
    RunService.Heartbeat:Wait()
end
sample("task.wait()", function() task.wait() end)
sample("task.wait(0.05)", function() task.wait(0.05) end)
sample("wait()", function() wait() end)
sample("task.delay(0)", function()
    local thread = coroutine.running()
    task.delay(0, function() task.spawn(thread) end)
    coroutine.yield()
end)
sample("task.delay(0.05)", function()
    local thread = coroutine.running()
    task.delay(0.05, function() task.spawn(thread) end)
    coroutine.yield()
end)
sample("task.defer", function()
    local thread = coroutine.running()
    task.defer(thread)
    coroutine.yield()
end)
sample("task.defer in Heartbeat", function()
    local thread = coroutine.running()
    RunService.Heartbeat:Once(function() task.defer(thread) end)
    coroutine.yield()
end)
sample("task.defer in PreSimulation", function()
    local thread = coroutine.running()
    RunService.PreSimulation:Once(function() task.defer(thread) end)
    coroutine.yield()
end)
for _, signal in signals do
    sample(signal .. ":Wait()", function() RunService[signal]:Wait() end)
end
for _, connection in connections do connection:Disconnect() end
