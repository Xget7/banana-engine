local curve = Instance.new("CompositeValueCurve")
local made = {}
for i, name in { "X", "Y", "Z" } do
    local child = Instance.new("FloatCurve")
    child.Name = name
    child.Parent = curve
    child:InsertKey(FloatCurveKey.new(0, i))
    made[i] = child
end

local function state(tag, item)
    curve.CurveType = item
    local components = curve:GetComponentCurves()
    local value = curve:GetValueAtTime(0)
    log(tag, #components, #curve:GetChildren(), typeof(value), tostring(value))
    for i, child in components do
        log(tag, i, child.Name, tostring(table.find(made, child)))
    end
end

state("vector3", Enum.CompositeValueCurveType.Vector3)
state("vector2", Enum.CompositeValueCurveType.Vector2)
state("color", Enum.CompositeValueCurveType.ColorRGB)
state("back", Enum.CompositeValueCurveType.Vector3)
curve:Destroy()
