-- The order Completed fires in when several tweens end on the same frame,
-- when one ends earlier, and when a handler starts a new tween.
local TweenService = game:GetService("TweenService")
local frame = 0
local function frames(n)
    for _ = 1, n do
        frame += 1
        task.wait()
    end
end
local parts = {}
local same = {}
for i = 1, 3 do
    parts[i] = Instance.new("Part")
    parts[i].Transparency = 0
    same[i] = TweenService:Create(parts[i], TweenInfo.new(0.2, Enum.EasingStyle.Linear), { Transparency = 1 })
    same[i].Completed:Connect(function()
        log("same", i, "frame", frame)
    end)
end
for i = 1, 3 do
    same[i]:Play()
end
frames(12)
log("same done", "frame", frame)
local early = Instance.new("Part")
early.Transparency = 0
local short = TweenService:Create(early, TweenInfo.new(0.1, Enum.EasingStyle.Linear), { Transparency = 1 })
local long = TweenService:Create(early, TweenInfo.new(0.3, Enum.EasingStyle.Linear), { Reflectance = 1 })
short.Completed:Connect(function()
    log("short", "frame", frame)
end)
long.Completed:Connect(function()
    log("long", "frame", frame)
end)
short:Play()
frames(1)
long:Play()
frames(20)
log("both done", short.PlaybackState, long.PlaybackState, "frame", frame)
local spawner = Instance.new("Part")
spawner.Transparency = 0
local first = TweenService:Create(spawner, TweenInfo.new(0.1, Enum.EasingStyle.Linear), { Transparency = 0.5 })
local second
first.Completed:Connect(function()
    log("first", "frame", frame)
    second:Play()
end)
second = TweenService:Create(spawner, TweenInfo.new(0.1, Enum.EasingStyle.Linear), { Transparency = 1 })
second.Completed:Connect(function()
    log("second", "frame", frame)
end)
first:Play()
frames(14)
log("spawned done", "frame", frame)
spawner:Destroy()
for i = 1, 3 do
    parts[i]:Destroy()
end
early:Destroy()
