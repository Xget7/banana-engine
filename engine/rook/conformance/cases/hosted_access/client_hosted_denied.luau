--! client
-- A local script's view of the hosted services. Every call must raise an
-- access error: a client has no server DataModel and must never answer as
-- if it reached Roblox's game servers.
local function probe(label, f)
    local ok, value = pcall(f)
    if ok then
        log(label, "OK", typeof(value), tostring(value))
    else
        log(label, "ERR", (tostring(value):gsub("^[^:]*:%d+: ", "")))
    end
end
local RunService = game:GetService("RunService")
log("context", RunService:IsStudio(), RunService:IsServer(), RunService:IsClient())
local DataStoreService = game:GetService("DataStoreService")
probe("datastore.GetDataStore", function() return DataStoreService:GetDataStore("hosted_access") end)
probe("datastore.GetGlobalDataStore", function() return DataStoreService:GetGlobalDataStore() end)
probe("datastore.GetOrderedDataStore", function() return DataStoreService:GetOrderedDataStore("hosted_access") end)
probe("datastore.GetRequestBudget", function() return DataStoreService:GetRequestBudgetForRequestType(Enum.DataStoreRequestType.GetAsync) end)
probe("datastore.ListDataStoresAsync", function() return DataStoreService:ListDataStoresAsync() end)
local MemoryStoreService = game:GetService("MemoryStoreService")
probe("memory.GetHashMap", function() return MemoryStoreService:GetHashMap("hosted_access") end)
probe("memory.GetQueue", function() return MemoryStoreService:GetQueue("hosted_access") end)
probe("memory.GetSortedMap", function() return MemoryStoreService:GetSortedMap("hosted_access") end)
local MessagingService = game:GetService("MessagingService")
probe("messaging.PublishAsync", function() return MessagingService:PublishAsync("hosted_access", "payload") end)
probe("messaging.SubscribeAsync", function() return MessagingService:SubscribeAsync("hosted_access", function() end) end)
local ConfigService = game:GetService("ConfigService")
probe("config.GetConfigAsync", function() return ConfigService:GetConfigAsync() end)
probe("config.GetConfigForPlayerAsync", function() return ConfigService:GetConfigForPlayerAsync(game.Players.LocalPlayer) end)
probe("config.SetTestingValue", function() return ConfigService:SetTestingValue("hosted_access", 1) end)
