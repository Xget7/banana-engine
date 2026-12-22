-- Which goals TweenService:Create takes, and how the values that cannot be
-- blended move.
local TweenService = game:GetService("TweenService")
local function attempt(name, callback)
    local result = table.pack(pcall(callback))
    for i = 1, result.n do
        result[i] = string.gsub(tostring(result[i]), "^[^\n]-:%d+: ", "")
    end
    log(name, table.concat(result, " "))
end
local quick = TweenInfo.new(0.2, Enum.EasingStyle.Linear)
local part = Instance.new("Part")
part.Material = Enum.Material.Plastic
attempt("enum", function() return TweenService:Create(part, quick, { Material = Enum.Material.Wood }).ClassName end)
attempt("enum name", function() return TweenService:Create(part, quick, { Material = "Wood" }).ClassName end)
attempt("other enum", function() return TweenService:Create(part, quick, { Material = Enum.PartType.Ball }) end)
attempt("string", function() return TweenService:Create(part, quick, { Name = "other" }) end)
attempt("wrong type", function() return TweenService:Create(part, quick, { Transparency = Vector3.one }) end)
attempt("unknown", function() return TweenService:Create(part, quick, { Missing = 1 }) end)
attempt("list", function() return TweenService:Create(part, quick, { 1 }) end)
attempt("read only", function() return TweenService:Create(part, quick, { Mass = 3 }).ClassName end)
attempt("empty", function() return TweenService:Create(part, quick, {}).ClassName end)
attempt("no goals", function() return TweenService:Create(part, quick) end)
attempt("no info", function() return TweenService:Create(part) end)
attempt("no instance", function() return TweenService:Create() end)
local function changes(name, object, property, goal, info)
    local ok, tween = pcall(TweenService.Create, TweenService, object, info, { [property] = goal })
    if not ok then
        log(name, "rejected")
        return
    end
    local ratio = Instance.new("NumberValue")
    local control = TweenService:Create(ratio, info, { Value = 1 })
    local seen = { tostring(object[property]) }
    local early, wrong = false, 0
    local start = object[property]
    control:Play()
    tween:Play()
    for _ = 1, 600 do
        task.wait()
        local now = object[property]
        if tostring(now) ~= seen[#seen] then table.insert(seen, tostring(now)) end
        if now == goal and tween.PlaybackState == Enum.PlaybackState.Playing then early = true end
        if (now == goal) ~= (ratio.Value >= 1) then wrong += 1 end
        if tween.PlaybackState == Enum.PlaybackState.Completed then break end
    end
    log(name, table.concat(seen, " > "), "before the end", early, "follows eased value", wrong == 0, "started", start)
end
changes("enum linear", part, "Material", Enum.Material.Wood, quick)
part.Material = Enum.Material.Plastic
changes("enum overshoot", part, "Material", Enum.Material.Wood, TweenInfo.new(0.5, Enum.EasingStyle.Back, Enum.EasingDirection.Out))
part.CanCollide = true
changes("boolean linear", part, "CanCollide", false, quick)
part.CanCollide = true
changes("boolean overshoot", part, "CanCollide", false, TweenInfo.new(0.5, Enum.EasingStyle.Back, Enum.EasingDirection.Out))
local whole, real = Instance.new("IntValue"), Instance.new("NumberValue")
local up = TweenInfo.new(0.6, Enum.EasingStyle.Linear)
for _, goal in { 3, -3 } do
    whole.Value, real.Value = 0, 0
    local a, b = TweenService:Create(whole, up, { Value = goal }), TweenService:Create(real, up, { Value = goal })
    a:Play()
    b:Play()
    local rules = { nearest = true, floor = true, truncate = true, ceil = true }
    for _ = 1, 600 do
        task.wait()
        local x = real.Value
        rules.nearest = rules.nearest and whole.Value == math.round(x)
        rules.floor = rules.floor and whole.Value == math.floor(x)
        rules.ceil = rules.ceil and whole.Value == math.ceil(x)
        rules.truncate = rules.truncate and whole.Value == (if x < 0 then math.ceil(x) else math.floor(x))
        if b.PlaybackState == Enum.PlaybackState.Completed then break end
    end
    log("integer", goal, "nearest", rules.nearest, "floor", rules.floor, "truncate", rules.truncate, "ceil", rules.ceil)
end
part:Destroy()
