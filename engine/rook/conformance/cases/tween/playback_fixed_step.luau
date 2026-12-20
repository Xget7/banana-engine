-- A linear tween followed frame by frame. task.wait() resumes after one
-- Heartbeat, so the frame count is fixed. Only the controls are logged: the
-- state at each stage, whether the value is around half, and the exact
-- endpoints, so a recording tolerates one frame of drift.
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
local function aroundHalf(v)
    return v > 0.4 and v < 0.6
end
local p = Instance.new("Part")
p.Transparency = 0
local t = TweenService:Create(p, TweenInfo.new(0.6, Enum.EasingStyle.Linear), { Transparency = 1 })
t.Completed:Connect(function(state)
    log("Completed", state, format(p.Transparency), "frame", frame)
end)
log("begin", t.PlaybackState, format(p.Transparency))
t:Play()
log("play", t.PlaybackState)
frames(18)
log("half", t.PlaybackState, "around half", aroundHalf(p.Transparency), format(p.Transparency), "frame", frame)
frames(20)
log("end", t.PlaybackState, format(p.Transparency), "frame", frame)
p.Transparency = 0
t:Play()
log("replay", t.PlaybackState, format(p.Transparency), "frame", frame)
frames(38)
log("replayed", t.PlaybackState, format(p.Transparency), "frame", frame)
p:Destroy()
