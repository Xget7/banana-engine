-- Pause freezes the value and the elapsed time; Play carries on from there
-- instead of restarting. Pause during DelayTime does nothing.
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
local t = TweenService:Create(p, TweenInfo.new(0.8, Enum.EasingStyle.Linear), { Transparency = 1 })
t.Completed:Connect(function(state)
    log("Completed", state, format(p.Transparency))
end)
t:Play()
while p.Transparency < 0.5 do task.wait() end
t:Pause()
local atPause = p.Transparency
log("paused", t.PlaybackState, atPause >= 0.5 and atPause < 1)
t:Pause()
task.wait(0.3)
log("frozen", t.PlaybackState, p.Transparency == atPause)
local start = time()
t:Play()
log("resumed", t.PlaybackState, p.Transparency == atPause)
untilState(t, Enum.PlaybackState.Completed)
task.wait()
task.wait()
log("finished", t.PlaybackState, format(p.Transparency), "only the rest", time() - start < 0.75)
local delayed = TweenService:Create(p, TweenInfo.new(0.2, Enum.EasingStyle.Linear, Enum.EasingDirection.In, 0, false, 0.3), { Transparency = 0 })
delayed.Completed:Connect(function(state)
    log("delayed Completed", state, format(p.Transparency))
end)
delayed:Play()
log("delayed", delayed.PlaybackState)
delayed:Pause()
log("paused while delayed", delayed.PlaybackState, format(p.Transparency))
log("delay over", untilState(delayed, Enum.PlaybackState.Playing))
untilState(delayed, Enum.PlaybackState.Completed)
task.wait()
task.wait()
log("delayed done", delayed.PlaybackState, format(p.Transparency))
p:Destroy()
