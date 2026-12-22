-- Which clock a tween follows. Property values are recorded at every
-- RunService event and compared afterwards with models built from the
-- measured Heartbeat steps, so the result does not depend on frame rate.
-- Uneven work in each frame keeps the steps apart. A row lists every model
-- that fits: first step counted, delay and pass remainders, and frames behind.
local TweenService = game:GetService("TweenService")
local RunService = game:GetService("RunService")
local LINEAR, IN = Enum.EasingStyle.Linear, Enum.EasingDirection.In
local function record(info, seconds)
    local steps, rows, connections = {}, {}, {}
    local part = Instance.new("Part")
    part.Transparency = 0
    local phase, completed = "PostSimulation", nil
    for _, name in { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } do
        rows[name] = {}
        table.insert(connections, RunService[name]:Connect(function(dt)
            phase = name
            if name == "Heartbeat" then
                table.insert(steps, dt)
                local busy = os.clock() + (#steps * 7 % 5) * 0.004
                while os.clock() < busy do end
            end
            rows[name][if name == "Heartbeat" then #steps else #steps + 1] = part.Transparency
        end))
    end
    RunService.Heartbeat:Wait()
    local tween = TweenService:Create(part, info, { Transparency = 1 })
    table.insert(connections, tween.Completed:Connect(function()
        completed = phase
    end))
    local first = #steps + 1
    tween:Play()
    task.wait(seconds)
    for _, connection in connections do connection:Disconnect() end
    tween:Cancel()
    part:Destroy()
    return steps, rows, first, completed
end
local function model(steps, first, info, carryDelay, carryPass)
    local values, value, elapsed, pass = {}, 0, 0, 0
    local waiting = info.DelayTime > 0
    local passes = (info.RepeatCount + 1) * (if info.Reverses then 2 else 1)
    for i = first, #steps do
        elapsed += steps[i]
        for _ = 1, 8 do
            if pass >= passes then break end
            if waiting then
                if elapsed < info.DelayTime then break end
                elapsed = if carryDelay then elapsed - info.DelayTime else 0
                waiting = false
            end
            local raw = math.min(elapsed / info.Time, 1)
            local back = info.Reverses and pass % 2 == 1
            value = if back then 1 - raw else raw
            if raw < 1 then break end
            pass += 1
            elapsed = if carryPass then elapsed - info.Time else 0
            waiting = info.DelayTime > 0 and not (info.Reverses and pass % 2 == 1)
            if not carryPass then break end
        end
        values[i] = value
    end
    return values
end
local function matches(values, seen, first, last, lag)
    for i = first + 2, last do
        if values[i - lag] and seen[i] and math.abs(values[i - lag] - seen[i]) > 0.00002 then return false end
    end
    return true
end
for _, case in {
    { "plain", TweenInfo.new(0.5, LINEAR, IN), 1 },
    { "delay", TweenInfo.new(0.3, LINEAR, IN, 0, false, 0.2), 1 },
    { "repeat", TweenInfo.new(0.2, LINEAR, IN, 3), 1.4 },
    { "reverse", TweenInfo.new(0.2, LINEAR, IN, 0, true), 1 },
    { "repeat reverse", TweenInfo.new(0.15, LINEAR, IN, 1, true), 1.2 },
    { "repeat delay", TweenInfo.new(0.15, LINEAR, IN, 2, false, 0.1), 1.4 },
    { "repeat reverse delay", TweenInfo.new(0.15, LINEAR, IN, 1, true, 0.1), 1.4 },
} do
    local name, info, seconds = table.unpack(case)
    local steps, rows, first, completed = record(info, seconds)
    log(name, "Completed after", completed)
    for _, signal in { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } do
        local found = {}
        for from = 0, 2 do
            for _, carryDelay in { false, true } do
                for _, carryPass in { false, true } do
                    local values = model(steps, first + from, info, carryDelay, carryPass)
                    for lag = 0, 2 do
                        if matches(values, rows[signal], first + from, #steps, lag) then
                            table.insert(found, string.format("from%d/%s/%s/lag%d", from, if carryDelay then "keep" else "drop", if carryPass then "keep" else "drop", lag))
                        end
                    end
                end
            end
        end
        log(name, signal, if #found == 0 then "no model" else table.concat(found, " "))
    end
end
