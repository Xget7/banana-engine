-- A linear tween from Begin through Completed, then replayed from a reset
-- property. Elapsed time is compared with the summed Heartbeat steps, so the
-- result does not depend on the frame rate.
local TweenService = game:GetService("TweenService")
local RunService = game:GetService("RunService")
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
local t = TweenService:Create(p, TweenInfo.new(0.6, Enum.EasingStyle.Linear), { Transparency = 1 })
t.Completed:Connect(function(state)
    log("Completed", state, format(p.Transparency))
end)
log("begin", t.PlaybackState, format(p.Transparency))
for pass = 1, 2 do
    p.Transparency = 0
    t:Play()
    log("play", pass, t.PlaybackState, format(p.Transparency))
    local elapsed, last, rising, longest = 0, 0, true, 0
    while t.PlaybackState == Enum.PlaybackState.Playing and elapsed < 5 do
        local dt = RunService.Heartbeat:Wait()
        elapsed += dt
        longest = math.max(longest, dt)
        rising = rising and p.Transparency >= last
        last = p.Transparency
    end
    task.wait()
    task.wait()
    log("end", pass, t.PlaybackState, format(p.Transparency), "rising", rising, "on time", math.abs(elapsed - 0.6) <= longest * 2 + 0.001)
end
p:Destroy()
