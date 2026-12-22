local function check(name, callback)
    local ok, result = pcall(callback)
    log(name, ok, tostring(result))
end

local positive = Instance.new("CompositeValueCurve")
positive.CurveType = Enum.CompositeValueCurveType.ColorRGB
local channels = positive:GetComponentCurves()
log("positive components", #channels)
for i, value in { 1, 0.5, 0 } do
    if channels[i] then
        channels[i]:InsertKey(FloatCurveKey.new(0, value))
    end
end
local color = positive:GetValueAtTime(0)
log("positive", typeof(color), if color then string.format("%.4f,%.4f,%.4f", color.R, color.G, color.B) else "nil")

local negative = Instance.new("CompositeValueCurve")
local stray = Instance.new("FloatCurve")
stray.Name = "X"
stray.Parent = negative
stray:InsertKey(FloatCurveKey.new(0, 7))
negative.CurveType = Enum.CompositeValueCurveType.Vector2
local components = negative:GetComponentCurves()
log(
    "stray",
    #negative:GetChildren(),
    #components,
    table.find(components, stray) ~= nil,
    string.format("%.4f", stray:GetValueAtTime(0)),
    tostring(negative:GetValueAtTime(0))
)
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
positive:Destroy()
negative:Destroy()
