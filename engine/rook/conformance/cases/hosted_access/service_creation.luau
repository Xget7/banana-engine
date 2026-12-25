-- Service identity: a service is a locked child of the DataModel. A game
-- script gets it by name but cannot create or reparent it.
local function probe(label, f)
    local ok, value = pcall(f)
    if ok then
        log(label, "OK", typeof(value))
        return value
    end
    log(label, "ERR", (tostring(value):gsub("^[^:]*:%d+: ", "")))
    return nil
end
local DataStoreService = probe("get DataStoreService", function() return game:GetService("DataStoreService") end)
log("className", DataStoreService.ClassName)
log("name", DataStoreService.Name)
log("parent is game", DataStoreService.Parent == game)
log("same instance", DataStoreService == game:GetService("DataStoreService"))
log("find service", game:FindService("DataStoreService") == DataStoreService)
probe("find unknown", function() return game:FindService("NotAService") end)
probe("get unknown service", function() return game:GetService("NotAService") end)
probe("new DataStoreService", function() return Instance.new("DataStoreService") end)
probe("new HttpRbxApiService", function() return Instance.new("HttpRbxApiService") end)
probe("new DataStore", function() return Instance.new("DataStore") end)
probe("reparent DataStoreService", function() DataStoreService.Parent = workspace end)
local HttpRbxApiService = probe("get HttpRbxApiService", function() return game:GetService("HttpRbxApiService") end)
log("rbx api parent is game", HttpRbxApiService.Parent == game)
