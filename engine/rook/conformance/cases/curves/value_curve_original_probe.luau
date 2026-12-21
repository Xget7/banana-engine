local function pair(result)
    return tostring(result[1]) .. "/" .. tostring(result[2])
end

local value = Instance.new("ValueCurve")
log("value empty", value.Length, tostring(value.ValueType), #value:GetKeys())
log("value insert 0", pair(value:InsertKeyValue(0, 2, Enum.KeyInterpolationMode.Linear)))
log("value insert 2", pair(value:InsertKeyValue(2, 6, Enum.KeyInterpolationMode.Linear)))
log("value filled", value.Length, tostring(value.ValueType), #value:GetKeys())
for i, key in value:GetKeys() do
    log("value key", i, key.Time, key.Value, tostring(key.Interpolation))
end
local indices = value:GetKeyIndicesAtTime(1)
log("value indices", indices[1], indices[2])
for _, t in { -1, 0, 1, 2, 3 } do
    log("value sample", t, tostring(value:GetValueAtTime(t)))
end
local ok, err = pcall(function()
    return value:GetValueAtTime("invalid")
end)
log("value invalid", ok, tostring(err))

local float = Instance.new("FloatCurve")
log("float insert 0", pair(float:InsertKey(FloatCurveKey.new(0, 2, Enum.KeyInterpolationMode.Linear))))
log("float insert 2", pair(float:InsertKey(FloatCurveKey.new(2, 6, Enum.KeyInterpolationMode.Linear))))
log("float filled", #float:GetKeys())
for i, key in float:GetKeys() do
    log("float key", i, key.Time, key.Value, tostring(key.Interpolation))
end
for _, t in { -1, 0, 1, 2, 3 } do
    log("float sample", t, tostring(float:GetValueAtTime(t)))
end

value:Destroy()
float:Destroy()
