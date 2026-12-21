for _, item in Enum.CompositeValueCurveType:GetEnumItems() do
    local curve = Instance.new("CompositeValueCurve")
    curve.CurveType = item
    local children = curve:GetComponentCurves()
    local names = {}
    for i, child in children do
        names[i] = child.Name .. ":" .. child.ClassName
    end
    log(item.Name, #children, table.concat(names, ","), typeof(curve:GetValueAtTime(0)))
    curve:Destroy()
end
