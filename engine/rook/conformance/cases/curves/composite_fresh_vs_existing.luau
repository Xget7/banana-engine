local function names(components)
    local out = {}
    for i, child in components do
        out[i] = child.Name
    end
    return #components .. ":" .. table.concat(out, ",")
end

local fresh = Instance.new("CompositeValueCurve")
fresh.CurveType = Enum.CompositeValueCurveType.Vector3
local first = fresh:GetComponentCurves()
local second = fresh:GetComponentCurves()
log("fresh", names(first), names(second), #fresh:GetChildren())
for i, child in first do
    log("fresh same", i, second[i] == child)
end

local existing = Instance.new("CompositeValueCurve")
existing.CurveType = Enum.CompositeValueCurveType.Vector3
local made = Instance.new("FloatCurve")
made.Name = "Y"
made.Parent = existing
made:InsertKey(FloatCurveKey.new(0, 8))
local found = existing:GetComponentCurves()
log("existing", names(found), table.find(found, made) ~= nil, #existing:GetChildren())
log("existing sample", tostring(existing:GetValueAtTime(0)), tostring(made:GetValueAtTime(0)))

fresh:Destroy()
existing:Destroy()
