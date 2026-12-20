-- Fixed time steps separate the spring response from the frame scheduler.
local service = game:GetService("TweenService")
local function sample(name, current, target, rate, seconds, cap, dt)
    local ok, value, velocity = pcall(function()
        return service:SmoothDamp(current, target, rate, seconds, cap, dt)
    end)
    if not ok then
        log(name, "rejected")
        return
    end
    local function components(v)
        if typeof(v) == "CFrame" then return {v:GetComponents()} end
        if typeof(v) == "Vector3" then return {v.X, v.Y, v.Z} end
        if typeof(v) == "Vector2" then return {v.X, v.Y} end
        return {v}
    end
    local function format(v)
        local parts = {}
        for _, component in components(v) do
            table.insert(parts, string.format("%.6f", if math.abs(component) < 0.0000005 then 0 else component))
        end
        return table.concat(parts, ",")
    end
    log(name, typeof(value), format(value), typeof(velocity), format(velocity))
end
sample("scalar", 0, 1, 0, 1, nil, 0.5)
sample("speed", 0, 20, 0, 0.25, 3, 0.1)
sample("initial", 1, 0, -4, 0.75, nil, 0.6)
sample("instant", 1, 3, 0, 0, nil, 0.1)
sample("zero dt", 1, 3, 2, 0.5, nil, 0)
sample("negative dt", 1, 3, 2, 0.5, nil, -0.1)
sample("planar", Vector2.zero, Vector2.new(3, 4), Vector2.zero, 0.5, 2, 0.1)
sample("spatial", Vector3.zero, Vector3.new(3, 4, 5), Vector3.yAxis, 0.5, 2, 0.1)
sample("rotation", CFrame.identity, CFrame.new(1, 2, 3) * CFrame.Angles(0, 1, 0), CFrame.identity, 0.25, nil, 0.1)
sample("mismatch", 0, Vector3.zero, 0, 1, nil, 0.1)
