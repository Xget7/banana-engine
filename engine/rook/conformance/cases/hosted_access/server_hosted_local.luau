-- A game server script reaching hosted services with no endpoint
-- configured: each answers from this session only, and nothing leaves the
-- machine. Values are logged field by field so the trace is deterministic.
local function probe(label, f)
    local ok, value = pcall(f)
    if ok then
        log(label, "OK", typeof(value), if typeof(value) == "number" or typeof(value) == "string" or typeof(value) == "boolean" or typeof(value) == "nil" then tostring(value) else "")
        return value
    end
    log(label, "ERR", (tostring(value):gsub("^[^:]*:%d+: ", "")))
    return nil
end
local DataStoreService = game:GetService("DataStoreService")
local store = DataStoreService:GetDataStore("hosted_access_local")
local version = probe("datastore.SetAsync", function() return store:SetAsync("key", { n = 1 }) end)
probe("datastore.GetAsync", function() return store:GetAsync("key").n end)
probe("datastore.IncrementAsync", function() return store:IncrementAsync("count", 2) end)
probe("datastore.UpdateAsync", function()
    local value = store:UpdateAsync("key", function(old) return { n = (old and old.n or 0) + 1 } end)
    return value.n
end)
probe("datastore.GetVersionAsync", function() return store:GetVersionAsync("key", version) ~= nil end)
probe("datastore.RemoveAsync", function() return store:RemoveAsync("key") ~= nil end)
probe("datastore.GetAsync removed", function() return store:GetAsync("key") end)
probe("datastore.GetRequestBudget", function() return DataStoreService:GetRequestBudgetForRequestType(Enum.DataStoreRequestType.GetAsync) >= 0 end)
local MemoryStoreService = game:GetService("MemoryStoreService")
local hash = MemoryStoreService:GetHashMap("hosted_access_local")
probe("memory hash.SetAsync", function() return hash:SetAsync("key", { n = 1 }, 60) end)
probe("memory hash.GetAsync", function() return hash:GetAsync("key").n end)
probe("memory hash.RemoveAsync", function() return hash:RemoveAsync("key") ~= nil end)
probe("memory hash.GetAsync removed", function() return hash:GetAsync("key") end)
local queue = MemoryStoreService:GetQueue("hosted_access_local")
probe("memory queue.AddAsync", function() return queue:AddAsync("item", 60) end)
local items = probe("memory queue.ReadAsync", function() return queue:ReadAsync(1, false, 0) end)
log("memory queue item", if items then items[1] else nil)
local sorted = MemoryStoreService:GetSortedMap("hosted_access_local")
probe("memory sorted.SetAsync", function() return sorted:SetAsync("key", 2, 60) end)
probe("memory sorted.GetAsync", function() return sorted:GetAsync("key") end)
local MessagingService = game:GetService("MessagingService")
local delivered = nil
local subscription = probe("messaging.SubscribeAsync", function() return MessagingService:SubscribeAsync("hosted_access_local", function(message) delivered = message.Data end) end)
probe("messaging.PublishAsync", function() return MessagingService:PublishAsync("hosted_access_local", "payload") end)
task.wait(0.2)
log("messaging delivered", delivered)
if subscription then subscription:Disconnect() end
local ConfigService = game:GetService("ConfigService")
probe("config.SetTestingValue", function() return ConfigService:SetTestingValue("hosted_access", 3) end)
local snapshot = probe("config.GetConfigAsync", function() return ConfigService:GetConfigAsync() end)
if snapshot then
    probe("config snapshot.GetValue", function() return snapshot:GetValue("hosted_access") end)
    probe("config snapshot.Refresh", function() return snapshot:Refresh() end)
end
