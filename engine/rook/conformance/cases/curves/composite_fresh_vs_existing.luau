local fresh = Instance.new("CompositeValueCurve")
fresh.CurveType = Enum.CompositeValueCurveType.Vector3
local first = fresh:GetComponentCurves()
local second = fresh:GetComponentCurves()
log("fresh", #first, first[1].Name, first[2].Name, first[3].Name, #second, tostring(second[1] == first[1]))

local existing = Instance.new("CompositeValueCurve")
existing.CurveType = Enum.CompositeValueCurveType.Vector3
local made = Instance.new("FloatCurve")
made.Name = "Y"
made.Parent = existing
made:InsertKey(FloatCurveKey.new(0, 8))
local found = existing:GetComponentCurves()
log("existing", #found, found[1].Name, found[2].Name, found[3].Name, tostring(found[2] == made), #existing:GetChildren())
log("existing sample", tostring(existing:GetValueAtTime(0)))

fresh:Destroy()
existing:Destroy()
