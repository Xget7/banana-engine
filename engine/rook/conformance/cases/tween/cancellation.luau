-- Cancel stops the tween where it is, reports Cancelled through Completed,
-- and leaves the property alone afterwards. Playing it again starts from the
-- value it stopped at. Cancelling a finished tween does nothing.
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
local atCancel = p.Transparency
log("playing", t.PlaybackState, format(atCancel), "frame", frame)
t:Cancel()
log("cancelled", t.PlaybackState, format(p.Transparency), "frame", frame)
frames(6)
log("frozen", t.PlaybackState, p.Transparency == atCancel, format(p.Transparency), "frame", frame)
t:Play()
log("replay", t.PlaybackState, format(p.Transparency), "frame", frame)
frames(26)
log("replayed", t.PlaybackState, format(p.Transparency), "frame", frame)
t:Cancel()
log("cancel completed", t.PlaybackState, format(p.Transparency), "frame", frame)
local delayed = TweenService:Create(p, TweenInfo.new(0.1, Enum.EasingStyle.Linear, Enum.EasingDirection.In, 0, false, 0.2), { Transparency = 0 })
delayed.Completed:Connect(function(state)
    log("delayed Completed", state, format(p.Transparency), "frame", frame)
end)
delayed:Play()
log("delayed", delayed.PlaybackState)
delayed:Cancel()
log("delayed cancelled", delayed.PlaybackState, format(p.Transparency), "frame", frame)
frames(3)
log("delayed frozen", delayed.PlaybackState, format(p.Transparency), "frame", frame)
p:Destroy()
