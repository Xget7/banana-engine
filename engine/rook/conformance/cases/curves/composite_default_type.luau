local curve = Instance.new("CompositeValueCurve")
log("default", tostring(curve.CurveType))
local children = curve:GetComponentCurves()
log("default children", #children)
for i, child in children do
    log("default child", i, child.ClassName, child.Name, tostring(child.Parent == curve))
end
log("default sample", typeof(curve:GetValueAtTime(0)), tostring(curve:GetValueAtTime(0)))
curve.CurveType = Enum.CompositeValueCurveType.Vector2
log("vector2", tostring(curve.CurveType))
local vector = curve:GetComponentCurves()
log("vector2 children", #vector)
for i, child in vector do
    log("vector2 child", i, child.ClassName, child.Name, tostring(child.Parent == curve))
end
log("vector2 sample", typeof(curve:GetValueAtTime(0)), tostring(curve:GetValueAtTime(0)))
curve:Destroy()
