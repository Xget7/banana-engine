-- SmoothDamp arguments that are missing, mistyped or negative.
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
sample("control", 0, 1, 0, 1, 10, 0.1)
sample("no arguments")
sample("no target", 0)
sample("no velocity", 0, 1)
sample("no smoothTime", 0, 1, 0)
sample("mixed target", 0, Vector3.one, 0, 1, 10, 0.1)
sample("mixed velocity", Vector3.zero, Vector3.one, 0, 1, 10, 0.1)
sample("cframe with vector velocity", CFrame.identity, CFrame.new(1, 0, 0), Vector3.zero, 1, 10, 0.1)
sample("strings", "a", "b", "c", 1, 10, 0.1)
sample("numeric strings", "0", "1", "0", 1, 10, 0.1)
sample("color", Color3.new(), Color3.new(1, 1, 1), Color3.new(), 1, 10, 0.1)
sample("string smoothTime", 0, 1, 0, "x", 10, 0.1)
sample("string maxSpeed", 0, 1, 0, 1, "x", 0.1)
sample("string dt", 0, 1, 0, 1, 10, "x")
sample("negative smoothTime", 0, 1, 0, -1, 10, 0.1)
sample("negative smoothTime with velocity", 0, 1, 2, -0.5, 10, 0.1)
sample("negative maxSpeed", 0, 1, 0, 1, -1, 0.1)
sample("negative maxSpeed with velocity", 0, 1, 2, 1, -1, 0.1)
sample("negative dt at zero smoothTime", 0, 1, 2, 0, 10, -0.1)
