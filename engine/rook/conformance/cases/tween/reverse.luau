-- Reverses runs forward, then back to the start before completing. The state
-- stays Playing through the return pass. Pause during the return pass keeps
-- the direction when it resumes.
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
local t = TweenService:Create(p, TweenInfo.new(0.6, Enum.EasingStyle.Linear, Enum.EasingDirection.In, 0, true), { Transparency = 1 })
t.Completed:Connect(function(state)
    log("Completed", state, format(p.Transparency))
end)
t:Play()
local peak, last = 0, 0
for _ = 1, 600 do
    task.wait()
    last = p.Transparency
    peak = math.max(peak, last)
    if last < peak and last < 0.7 then break end
end
log("returning", t.PlaybackState, "reached the goal", peak > 0.9, last > 0)
t:Pause()
local atPause = p.Transparency
task.wait(0.2)
log("paused in reverse", t.PlaybackState, p.Transparency == atPause)
t:Play()
local falling = true
last = atPause
while t.PlaybackState == Enum.PlaybackState.Playing do
    task.wait()
    falling = falling and p.Transparency <= last
    last = p.Transparency
end
task.wait()
task.wait()
log("returned", t.PlaybackState, falling, format(p.Transparency))
p:Destroy()
