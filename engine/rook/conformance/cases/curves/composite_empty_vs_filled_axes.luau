local curve = Instance.new("CompositeValueCurve")
curve.CurveType = Enum.CompositeValueCurveType.Vector3
local x, y, z = table.unpack(curve:GetComponentCurves())
local function sample(tag)
    local value = curve:GetValueAtTime(1)
    log(
        tag,
        string.format("%.4f,%.4f,%.4f", value.X, value.Y, value.Z),
        tostring(x:GetValueAtTime(1)),
        tostring(y:GetValueAtTime(1)),
        tostring(z:GetValueAtTime(1))
    )
end

sample("empty")
z:InsertKey(FloatCurveKey.new(0, 3, Enum.KeyInterpolationMode.Linear))
z:InsertKey(FloatCurveKey.new(2, 7, Enum.KeyInterpolationMode.Linear))
sample("only z")
x:InsertKey(FloatCurveKey.new(0, 1, Enum.KeyInterpolationMode.Linear))
x:InsertKey(FloatCurveKey.new(2, 5, Enum.KeyInterpolationMode.Linear))
sample("x and z")
y:InsertKey(FloatCurveKey.new(1, 9))
sample("all")
curve:Destroy()
