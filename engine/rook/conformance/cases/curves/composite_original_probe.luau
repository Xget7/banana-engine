local function show(value)
    if typeof(value) == "Vector3" then
        return string.format("%.4f,%.4f,%.4f", value.X, value.Y, value.Z)
    end
    return typeof(value) .. ":" .. tostring(value)
end

local curve = Instance.new("CompositeValueCurve")
log("default type", tostring(curve.CurveType))
curve.CurveType = Enum.CompositeValueCurveType.Vector3
log("set type", tostring(curve.CurveType))
local children = curve:GetComponentCurves()
log("children", #children)
for i, child in children do
    log("child", i, child.ClassName, child.Name, tostring(child.Parent == curve), child.Length)
end
local again = curve:GetComponentCurves()
log(
    "again",
    #again,
    tostring(again[1] == children[1]),
    tostring(again[2] == children[2]),
    tostring(again[3] == children[3])
)
local x = children[1]
if x then
    x:InsertKey(FloatCurveKey.new(0, 2, Enum.KeyInterpolationMode.Linear))
    x:InsertKey(FloatCurveKey.new(2, 6, Enum.KeyInterpolationMode.Linear))
end
log("x sample", if x then string.format("%.4f", x:GetValueAtTime(1)) else "nil")
log("composite sample", show(curve:GetValueAtTime(1)))
local ok, err = pcall(function()
    return curve:GetValueAtTime("invalid")
end)
log("invalid", ok, tostring(err))
curve:Destroy()
