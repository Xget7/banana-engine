local positive = Instance.new("CompositeValueCurve")
positive.CurveType = Enum.CompositeValueCurveType.ColorRGB
local r, g, b = table.unpack(positive:GetComponentCurves())
r:InsertKey(FloatCurveKey.new(0, 1))
g:InsertKey(FloatCurveKey.new(0, 0.5))
b:InsertKey(FloatCurveKey.new(0, 0))
local color = positive:GetValueAtTime(0)
log("positive", typeof(color), string.format("%.4f,%.4f,%.4f", color.R, color.G, color.B))

local negative = Instance.new("CompositeValueCurve")
local stray = Instance.new("FloatCurve")
stray.Name = "X"
stray.Parent = negative
stray:InsertKey(FloatCurveKey.new(0, 7))
negative.CurveType = Enum.CompositeValueCurveType.Vector2
local components = negative:GetComponentCurves()
log(
    "stray reused",
    #components,
    components[1].Name,
    tostring(components[1] == stray),
    string.format("%.4f", components[1]:GetValueAtTime(0))
)
local function check(name, callback)
    local ok, result = pcall(callback)
    log(name, ok, tostring(result))
end
check("sample nil time", function()
    return negative:GetValueAtTime()
end)
check("sample string time", function()
    return negative:GetValueAtTime("invalid")
end)
check("bad curve type", function()
    negative.CurveType = 5
    return negative.CurveType
end)
negative:Destroy()
