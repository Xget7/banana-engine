local std = ...
local ds = std.datastore
local sort = std.table.sort
return function(self, ascending, pageSize, minValue, maxValue)
    local size = if pageSize == nil then 50 else pageSize
    if std.type(size) ~= "number" or size < 1 or size > 100 or size % 1 ~= 0 then
        std.error("Expected an integer page size from 1 to 100", 2)
    end
    local entries = {}
    for key, value in ds.data(self) do
        if type(value) == "number"
            and (minValue == nil or value >= minValue)
            and (maxValue == nil or value <= maxValue) then
            entries[#entries + 1] = { key = key, value = value }
        end
    end
    sort(entries, function(a, b)
        if a.value == b.value then return a.key < b.key end
        if ascending then return a.value < b.value end
        return a.value > b.value
    end)
    return ds.pages(entries, size)
end
