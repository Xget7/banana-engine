-- Cancel stops the tween where it is, reports Cancelled through Completed,
-- and leaves the property alone afterwards. Playing it again starts from the
-- value it stopped at and takes the whole duration.
local TweenService = game:GetService("TweenService")
local function untilState(tween, state)
    for _ = 1, 600 do
        if tween.PlaybackState == state then return true end
        task.wait()
    end
    return false
end
local function format(v)
    return string.format("%.4f", v)
end
local p = Instance.new("Part")
p.Transparency = 0
local t = TweenService:Create(p, TweenInfo.new(0.4, Enum.EasingStyle.Linear), { Transparency = 1 })
local events = {}
t.Completed:Connect(function(state)
    table.insert(events, state.Name)
end)
local function settled(name, ...)
    task.wait()
    task.wait()
    log(name, t.PlaybackState, table.concat(events, ","), ...)
    table.clear(events)
end
t:Play()
while p.Transparency < 0.4 do task.wait() end
local atCancel = p.Transparency
t:Cancel()
log("cancelled", t.PlaybackState, p.Transparency == atCancel)
settled("frozen", p.Transparency == atCancel)
local start = time()
t:Play()
log("replay", t.PlaybackState, p.Transparency == atCancel)
untilState(t, Enum.PlaybackState.Completed)
local took = time() - start
settled("replayed", format(p.Transparency), "whole duration", took > 0.33)
t:Cancel()
settled("cancel completed", format(p.Transparency))
local delayed = TweenService:Create(p, TweenInfo.new(0.1, Enum.EasingStyle.Linear, Enum.EasingDirection.In, 0, false, 0.5), { Transparency = 0 })
delayed.Completed:Connect(function(state)
    log("delayed Completed", state, format(p.Transparency))
end)
delayed:Play()
log("delayed", delayed.PlaybackState)
delayed:Cancel()
task.wait(0.1)
log("delayed frozen", delayed.PlaybackState, format(p.Transparency))
p:Destroy()
