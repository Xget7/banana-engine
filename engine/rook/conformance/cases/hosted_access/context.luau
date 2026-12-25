-- Who runs a hosted_access case, and which service singletons exist.
-- A game server is a server DataModel; a local script is a client one.
local RunService = game:GetService("RunService")
log("server", RunService:IsServer())
log("client", RunService:IsClient())
log("run mode", RunService:IsRunMode())
local ok, value = pcall(function() return RunService:IsEdit() end)
log("edit", ok, (string.gsub(tostring(value), "^[^ ]+:%d+: ", "")))
log("data model", game.ClassName, game.Name)
for _, name in {
    "DataStoreService", "MemoryStoreService", "MessagingService", "ConfigService",
    "HttpService", "HttpRbxApiService", "TextService", "MarketplaceService",
    "BadgeService", "UserService", "PolicyService", "InsertService", "LogService",
    "ScriptContext", "Stats", "GroupService", "AvatarEditorService",
} do
    local ok, service = pcall(function() return game:GetService(name) end)
    log("service", name, ok, if ok then service.ClassName else service)
end
