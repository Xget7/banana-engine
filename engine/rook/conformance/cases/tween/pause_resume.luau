-- Pause freezes the value and the elapsed time; Play carries on from there
-- instead of restarting. Also checks Pause during DelayTime, which does
-- nothing (the tween stays Delayed).
local TweenService = game:GetService("TweenService")
local frame = 0
local function frames(n)
    for _ = 1, n do
        frame += 1
        task.wait()
    end
end
local function format(v)
    return string.format("%.4f", v)
end
local p = Instance.new("Part")
p.Transparency = 0
local t = TweenService:Create(p, TweenInfo.new(0.4, Enum.EasingStyle.Linear), { Transparency = 1 })
t.Completed:Connect(function(state)
    log("Completed", state, format(p.Transparency), "frame", frame)
end)
t:Play()
frames(6)
local atPause = p.Transparency
log("before pause", t.PlaybackState, format(atPause), "frame", frame)
t:Pause()
log("paused", t.PlaybackState, format(p.Transparency), "frame", frame)
frames(12)
log("frozen", t.PlaybackState, p.Transparency == atPause, format(p.Transparency), "frame", frame)
t:Play()
log("resumed", t.PlaybackState, format(p.Transparency), "frame", frame)
frames(20)
log("finished", t.PlaybackState, format(p.Transparency), "frame", frame)
local delayed = TweenService:Create(p, TweenInfo.new(0.1, Enum.EasingStyle.Linear, Enum.EasingDirection.In, 0, false, 0.2), { Transparency = 0 })
delayed.Completed:Connect(function(state)
    log("delayed Completed", state, format(p.Transparency), "frame", frame)
end)
delayed:Play()
log("delayed", delayed.PlaybackState)
delayed:Pause()
log("paused while delayed", delayed.PlaybackState)
frames(12)
log("delay over", delayed.PlaybackState, format(p.Transparency), "frame", frame)
frames(8)
log("delayed done", delayed.PlaybackState, format(p.Transparency), "frame", frame)
p:Destroy()
