local RunService = game:GetService("RunService")
local TweenService = game:GetService("TweenService")
local signals = { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" }
if RunService:IsClient() then
    table.insert(signals, 1, "PreRender")
    table.insert(signals, 2, "RenderStepped")
end
local latest, previous = {}, {}
local connections = {}
for _, name in signals do
    table.insert(connections, RunService[name]:Connect(function(dt)
        previous[name], latest[name] = latest[name], dt
    end))
end
local frame = 0
table.insert(connections, RunService.Heartbeat:Connect(function()
    frame += 1
    local busy = os.clock() + (frame * 7 % 5) * 0.004
    while os.clock() < busy do end
end))
local function damp(dt)
    return (TweenService:SmoothDamp(0, 1000, 0, 1, nil, dt))
end
for _ = 1, 5 do
    RunService.Heartbeat:Wait()
end
for _, inside in signals do
    local fits, moved, samples = {}, true, 0
    local connection = RunService[inside]:Connect(function()
        samples += 1
        if samples > 30 then return end
        local value = damp(nil)
        moved = moved and value > 0
        local candidates = { fixed60 = 1 / 60 }
        for name, dt in latest do candidates["latest " .. name] = dt end
        for name, dt in previous do candidates["previous " .. name] = dt end
        for name, dt in candidates do
            if fits[name] == nil then fits[name] = true end
            if math.abs(damp(dt) - value) > 0.0005 then fits[name] = false end
        end
    end)
    while samples < 30 do
        RunService.Heartbeat:Wait()
    end
    connection:Disconnect()
    local names = {}
    for name, fit in fits do
        if fit then table.insert(names, name) end
    end
    table.sort(names)
    log(inside, "moves", moved, "fits", if #names == 0 then "none" else table.concat(names, ", "))
end
for _, connection in connections do connection:Disconnect() end
