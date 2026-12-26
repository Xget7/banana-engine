local checked, failed = 0, 0
local function refused(label, text, f)
    checked += 1
    local ok, value = pcall(f)
    local got = if ok then "returned " .. tostring(value) else (tostring(value):gsub("^[^:]*:%d+: ", ""))
    if ok or got ~= text then
        failed += 1
        log("WRONG", label, got)
    end
end
refused("GroupService.GetGroupInfoAsync", "GroupService:GetGroupInfoAsync requires Roblox web services and is not available offline", function() return game:GetService("GroupService"):GetGroupInfoAsync(1) end)
refused("BadgeService.GetBadgeInfoAsync", "BadgeService:GetBadgeInfoAsync requires Roblox web services and is not available offline", function() return game:GetService("BadgeService"):GetBadgeInfoAsync(1) end)
refused("BadgeService.AwardBadge", "BadgeService:AwardBadge requires Roblox web services and is not available offline", function() return game:GetService("BadgeService"):AwardBadge(1, 1) end)
refused("BadgeService.AwardBadgeAsync", "BadgeService:AwardBadgeAsync requires Roblox web services and is not available offline", function() return game:GetService("BadgeService"):AwardBadgeAsync(1, 1) end)
refused("MarketplaceService.GetProductInfo", "MarketplaceService:GetProductInfo requires Roblox web services and is not available offline", function() return game:GetService("MarketplaceService"):GetProductInfo(1) end)
refused("HttpRbxApiService.RequestLimitedAsync", "HttpRbxApiService:RequestLimitedAsync is not implemented in Rook yet", function() return game:GetService("HttpRbxApiService"):RequestLimitedAsync({ Url = "https://example.com/", Method = "GET" }) end)
log("checked", checked, "failed", failed)
