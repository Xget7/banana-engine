local curve = Instance.new("CompositeValueCurve")
curve.CurveType = Enum.CompositeValueCurveType.Vector3
local first = curve:GetComponentCurves()
first[1]:InsertKey(FloatCurveKey.new(0, 4))
log("vector3", #first, first[1].Name, first[2].Name, first[3].Name, #curve:GetChildren())

curve.CurveType = Enum.CompositeValueCurveType.Vector2
local second = curve:GetComponentCurves()
log(
    "vector2",
    #second,
    second[1].Name,
    second[2].Name,
    tostring(second[1] == first[1]),
    tostring(second[2] == first[2]),
    #curve:GetChildren()
)

curve.CurveType = Enum.CompositeValueCurveType.ColorRGB
local third = curve:GetComponentCurves()
log("color", #third, third[1].Name, third[2].Name, third[3].Name, #curve:GetChildren())
log("color sample", typeof(curve:GetValueAtTime(0)), tostring(curve:GetValueAtTime(0)))

curve.CurveType = Enum.CompositeValueCurveType.Vector3
local back = curve:GetComponentCurves()
log(
    "back",
    #back,
    back[1].Name,
    back[2].Name,
    back[3].Name,
    tostring(back[1] == first[1]),
    tostring(back[1]:GetValueAtTime(0))
)
curve:Destroy()
