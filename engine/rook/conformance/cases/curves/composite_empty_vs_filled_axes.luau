local curve = Instance.new("CompositeValueCurve")
curve.CurveType = Enum.CompositeValueCurveType.Vector3
local axes = curve:GetComponentCurves()
log("components", #axes)
local function sample(tag)
    local value = curve:GetValueAtTime(1)
    log(tag, if value then string.format("%.4f,%.4f,%.4f", value.X, value.Y, value.Z) else "nil")
    for _, axis in axes do
        log(tag, axis.Name, tostring(axis:GetValueAtTime(1)))
    end
end
local function fill(index, ...)
    if axes[index] then
        for _, key in { ... } do
            axes[index]:InsertKey(key)
        end
    end
end

local mode = Enum.KeyInterpolationMode.Linear
sample("empty")
fill(3, FloatCurveKey.new(0, 3, mode), FloatCurveKey.new(2, 7, mode))
sample("only z")
fill(1, FloatCurveKey.new(0, 1, mode), FloatCurveKey.new(2, 5, mode))
sample("x and z")
fill(2, FloatCurveKey.new(1, 9))
sample("all")
curve:Destroy()
