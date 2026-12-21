local function round(value)
    if typeof(value) == "number" then
        return string.format("%.4f", value)
    end
    if typeof(value) == "Vector3" then
        return string.format("%.4f,%.4f,%.4f", value.X, value.Y, value.Z)
    end
    if typeof(value) == "Color3" then
        return string.format("%.4f,%.4f,%.4f", value.R, value.G, value.B)
    end
    return tostring(value)
end

local function probe(name, first, second)
    local curve = Instance.new("ValueCurve")
    local a = curve:InsertKeyValue(0, first, Enum.KeyInterpolationMode.Linear)
    local b = curve:InsertKeyValue(2, second, Enum.KeyInterpolationMode.Linear)
    local ok, sample = pcall(function()
        return curve:GetValueAtTime(1)
    end)
    log(
        name,
        curve.Length,
        tostring(curve.ValueType),
        tostring(a[1]) .. "/" .. tostring(a[2]),
        tostring(b[1]) .. "/" .. tostring(b[2]),
        ok,
        ok and round(sample) or tostring(sample)
    )
    curve:Destroy()
end

probe("number", 2, 6)
probe("vector3", Vector3.new(0, 0, 0), Vector3.new(2, 4, 6))
probe("color3", Color3.new(0, 0, 0), Color3.new(1, 0.5, 0.25))
probe("string", "a", "b")

local default = Instance.new("ValueCurve")
default:InsertKeyValue(0, 2)
default:InsertKeyValue(2, 6)
local key = default:GetKeyAtIndex(1)
log(
    "default interpolation",
    tostring(key.Interpolation),
    tostring(default:GetValueAtTime(0)),
    tostring(default:GetValueAtTime(1)),
    tostring(default:GetValueAtTime(2))
)
default:Destroy()
