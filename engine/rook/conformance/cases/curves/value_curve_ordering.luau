local curve = Instance.new("ValueCurve")
local function pair(result)
    return tostring(result[1]) .. "/" .. tostring(result[2])
end
local function dump(tag)
    local out = {}
    for i, key in curve:GetKeys() do
        out[i] = tostring(key.Time) .. "=" .. tostring(key.Value) .. "@" .. tostring(key.Interpolation)
    end
    log(tag, curve.Length, table.concat(out, " "))
end

dump("empty")
log("insert 2", pair(curve:InsertKeyValue(2, 20, Enum.KeyInterpolationMode.Linear)))
log("insert 0", pair(curve:InsertKeyValue(0, 0, Enum.KeyInterpolationMode.Linear)))
log("insert 1", pair(curve:InsertKeyValue(1, 10, Enum.KeyInterpolationMode.Linear)))
dump("ordered")
log("replace 1", pair(curve:InsertKeyValue(1, 11, Enum.KeyInterpolationMode.Linear)))
dump("replaced")
for _, t in { 0, 0.5, 1, 1.5, 2 } do
    log("sample", t, tostring(curve:GetValueAtTime(t)))
end
log("remove middle", curve:RemoveKeyAtIndex(2), curve.Length)
dump("removed")
curve:Destroy()
