-- SmoothDamp with infinite and NaN timing.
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
local huge, nan = math.huge, 0 / 0
sample("control", 0, 1, 0, 1, 10, 0.1)
sample("infinite smoothTime", 0, 1, 2, huge, 10, 0.1)
sample("nan smoothTime", 0, 1, 2, nan, 10, 0.1)
sample("infinite maxSpeed", 0, 1, 2, 1, huge, 0.1)
sample("nan maxSpeed", 0, 1, 2, 1, nan, 0.1)
sample("infinite dt", 0, 1, 2, 1, 10, huge)
sample("negative infinite dt", 0, 1, 2, 1, 10, -huge)
sample("nan dt", 0, 1, 2, 1, 10, nan)
