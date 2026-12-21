local curve = Instance.new("ValueCurve")
log("empty", curve.Length, tostring(curve.ValueType), #curve:GetKeys(), tostring(curve:GetValueAtTime(0)))
local indices = curve:GetKeyIndicesAtTime(0)
log("empty indices", indices[1], indices[2])

curve:InsertKeyValue(1, 5, Enum.KeyInterpolationMode.Linear)
log("single", curve.Length, tostring(curve.ValueType))
for _, t in { -1, 0, 1, 2, 5 } do
    log("single sample", t, tostring(curve:GetValueAtTime(t)))
end
local single = curve:GetKeyIndicesAtTime(1)
log("single indices", single[1], single[2])
curve:Destroy()
