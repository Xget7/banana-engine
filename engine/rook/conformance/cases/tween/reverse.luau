-- Reverses runs forward, then back to the start before completing. The state
-- stays Playing through the return pass; only the value turns around. Pause
-- during the return pass keeps the direction when it resumes.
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
local t = TweenService:Create(p, TweenInfo.new(0.3, Enum.EasingStyle.Linear, Enum.EasingDirection.In, 0, true), { Transparency = 1 })
t.Completed:Connect(function(state)
    log("Completed", state, format(p.Transparency), "frame", frame)
end)
t:Play()
frames(9)
log("forward half", t.PlaybackState, p.Transparency > 0.4 and p.Transparency < 0.6, format(p.Transparency), "frame", frame)
frames(9)
log("forward end", t.PlaybackState, p.Transparency > 0.95, format(p.Transparency), "frame", frame)
frames(9)
log("reverse half", t.PlaybackState, p.Transparency > 0.4 and p.Transparency < 0.6, format(p.Transparency), "frame", frame)
t:Pause()
local atPause = p.Transparency
log("paused in reverse", t.PlaybackState, format(atPause), "frame", frame)
frames(6)
log("frozen in reverse", t.PlaybackState, p.Transparency == atPause, format(p.Transparency), "frame", frame)
t:Play()
frames(10)
log("returned", t.PlaybackState, format(p.Transparency), "frame", frame)
p:Destroy()
