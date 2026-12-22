-- The order Completed fires in when several tweens end on the same frame,
-- when one ends earlier, and when a handler starts a new tween.
local TweenService = game:GetService("TweenService")
local events = {}
local function create(name, seconds, onDone)
    local part = Instance.new("Part")
    part.Transparency = 0
    local tween = TweenService:Create(part, TweenInfo.new(seconds, Enum.EasingStyle.Linear), { Transparency = 1 })
    tween.Completed:Connect(function(state)
        table.insert(events, name .. ":" .. state.Name)
        if onDone then onDone() end
    end)
    return tween
end
local function report(name)
    task.wait(0.8)
    log(name, table.concat(events, " "))
    table.clear(events)
end
local same = {}
for i = 1, 3 do
    same[i] = create("made" .. i, 0.2)
end
for i = 1, 3 do
    same[i]:Play()
end
report("same frame")
for _, i in { 2, 3, 1 } do
    same[i]:Play()
end
report("played 2 3 1")
local short, long = create("short", 0.1), create("long", 0.4)
short:Play()
long:Play()
report("short first")
long:Play()
short:Play()
report("long first")
local second = create("second", 0.1)
create("first", 0.1, function()
    second:Play()
    table.insert(events, "started:" .. second.PlaybackState.Name)
end):Play()
report("chained")
