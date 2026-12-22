-- SmoothDamp for Vector2, and maxSpeed left out for every type.
local TweenService = game:GetService("TweenService")
local function text(value)
    if value == nil then return "nil" end
    local parts
    if typeof(value) == "CFrame" then
        parts = { value:GetComponents() }
    elseif typeof(value) == "Vector3" then
        parts = { value.X, value.Y, value.Z }
    elseif typeof(value) == "Vector2" then
        parts = { value.X, value.Y }
    elseif typeof(value) == "number" then
        parts = { value }
    else
        return tostring(value)
    end
    for i, n in parts do
        parts[i] = if n ~= n then "nan" else string.format("%.5f", if math.abs(n) < 0.000005 then 0 else n)
    end
    return table.concat(parts, ",")
end
local function sample(name, ...)
    local result = table.pack(pcall(TweenService.SmoothDamp, TweenService, ...))
    if not result[1] then
        log(name, "refused", (string.gsub(tostring(result[2]), "^[^\n]-:%d+: ", "")))
        return
    end
    log(name, text(result[2]), text(result[3]))
end
for i, seconds in { 0, 0.25, 1 } do
    for j, dt in { -0.1, 0, 0.05, 0.5 } do
        for k, cap in { 0, 1, 1000 } do
            sample("vector2 " .. i .. j .. k, Vector2.new(1, -2), Vector2.new(-3, 5), Vector2.new(2, 1), seconds, cap, dt)
        end
    end
end
local pose, goal = CFrame.new(1, 2, 3) * CFrame.Angles(0.3, 0, 0), CFrame.new(-2, 6, 7) * CFrame.Angles(0, 1, 0)
for _, dt in { 0.05, 0.5 } do
    sample("number uncapped " .. dt, 1, 5, 3, 0.4, nil, dt)
    sample("vector2 uncapped " .. dt, Vector2.new(1, -2), Vector2.new(-3, 5), Vector2.new(2, 1), 0.4, nil, dt)
    sample("vector3 uncapped " .. dt, Vector3.one, Vector3.new(-2, 4, 5), Vector3.new(3, -2, 1), 0.4, nil, dt)
    sample("cframe uncapped " .. dt, pose, goal, CFrame.new(4, 0, -2), 0.4, nil, dt)
end
