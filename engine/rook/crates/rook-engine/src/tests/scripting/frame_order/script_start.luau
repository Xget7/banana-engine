-- A clone of this script runs the branch below when it starts.
local RunService = game:GetService("RunService")
local LogService = game:GetService("LogService")
local function kept(text)
    local found = 0
    for _, entry in LogService:GetLogHistory() do
        if string.find(entry.message, text, 1, true) then found += 1 end
    end
    return found
end
if script:GetAttribute("Text") then
    local shared_ = _G.RelayStart
    local text = script:GetAttribute("Text")
    local started = shared_.mark()
    print(text)
    local now = kept(text)
    task.wait()
    local first, firstKept = shared_.mark(), kept(text)
    task.wait()
    local second, secondKept = shared_.mark(), kept(text)
    shared_.finish(string.format("starts %s history %d, wait %s history %d, wait %s history %d",
        started, now, first, firstKept, second, secondKept))
    return
end
local signals = { "PreAnimation", "Stepped", "PreSimulation", "PostSimulation", "Heartbeat" }
if RunService:IsClient() then
    table.insert(signals, 1, "PreRender")
end
local initials = {
    PreRender = "R", PreAnimation = "A", PreSimulation = "S",
    PostSimulation = "T", Heartbeat = "H", Stepped = "P",
}
local tape, connections = {}, {}
for _, signal in signals do
    table.insert(connections, RunService[signal]:Connect(function() table.insert(tape, initials[signal]) end))
end
local from, result = 0, nil
_G.RelayStart = {
    mark = function()
        local text = table.concat(tape, "", from + 1)
        return if text == "" then "-" else text
    end,
    finish = function(text) result = text end,
}
local serial = 0
local function run(label, at)
    local seen = {}
    for _ = 1, 6 do
        serial += 1
        result = nil
        local clone = script:Clone()
        clone:SetAttribute("Text", "relay-start-" .. serial .. "-end")
        at(function()
            from = #tape
            clone.Parent = script.Parent
        end)
        for _ = 1, 8 do RunService.Heartbeat:Wait() end
        clone:Destroy()
        seen[tostring(result)] = true
    end
    local list = {}
    for value in seen do table.insert(list, value) end
    table.sort(list)
    log(label, table.concat(list, " / "))
end
run("main", function(place) place() end)
for _, signal in signals do
    run(signal, function(place) RunService[signal]:Once(place) end)
end
run("task.wait", function(place) task.wait() place() end)
run("task.defer", function(place) task.defer(place) end)
for _, connection in connections do connection:Disconnect() end
_G.RelayStart = nil
