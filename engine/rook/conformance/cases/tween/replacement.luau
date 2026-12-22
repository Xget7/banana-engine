-- When the replaced tween turns Cancelled, relative to RunService events,
-- and what Play or Cancel do to it before then.
local TweenService = game:GetService("TweenService")
local RunService = game:GetService("RunService")
local info = TweenInfo.new(0.5, Enum.EasingStyle.Linear)
for _, action in { "none", "play", "cancel", "stop new" } do
    local part = Instance.new("Part")
    part.Transparency = 0
    local old = TweenService:Create(part, info, { Transparency = 1 })
    local new = TweenService:Create(part, info, { Transparency = 0.5 })
    local events, connections = {}, {}
    for name, tween in { old = old, new = new } do
        table.insert(connections, tween.Completed:Connect(function(state)
            table.insert(events, name .. ":" .. state.Name)
        end))
    end
    old:Play()
    task.wait(0.1)
    RunService.Heartbeat:Wait()
    local seen = {}
    for _, name in { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } do
        table.insert(connections, RunService[name]:Connect(function()
            if #seen < 8 then
                table.insert(seen, name .. "=" .. old.PlaybackState.Name .. "/" .. #events)
            end
        end))
    end
    new:Play()
    if action == "play" then old:Play() end
    if action == "cancel" then old:Cancel() end
    if action == "stop new" then new:Cancel() end
    log(action, "at once", old.PlaybackState.Name, new.PlaybackState.Name, #events)
    task.wait(0.8)
    log(action, table.concat(seen, " "))
    log(action, "settled", old.PlaybackState.Name, new.PlaybackState.Name, table.concat(events, " "))
    for _, connection in connections do connection:Disconnect() end
    old:Cancel()
    new:Cancel()
    part:Destroy()
end
