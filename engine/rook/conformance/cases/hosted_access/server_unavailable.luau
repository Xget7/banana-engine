-- Hosted services with no local implementation: every member must raise
-- an explicit error, never answer nil or an empty value as if it had.
local function probe(label, f)
    local ok, value = pcall(f)
    if ok then
        log(label, "OK", typeof(value), tostring(value))
    else
        log(label, "ERR", (tostring(value):gsub("^[^:]*:%d+: ", "")))
    end
end
probe("GroupService.GetGroupInfoAsync", function() return game:GetService("GroupService"):GetGroupInfoAsync(1) end)
probe("BadgeService.GetBadgeInfoAsync", function() return game:GetService("BadgeService"):GetBadgeInfoAsync(1) end)
probe("BadgeService.AwardBadge", function() return game:GetService("BadgeService"):AwardBadge(1, 1) end)
probe("MarketplaceService.GetProductInfo", function() return game:GetService("MarketplaceService"):GetProductInfo(1) end)
probe("HttpService.GetSecret", function() return game:GetService("HttpService"):GetSecret("hosted_access") end)
probe("HttpRbxApiService.RequestLimitedAsync", function() return game:GetService("HttpRbxApiService"):RequestLimitedAsync({ Url = "https://example.com/", Method = "GET" }) end)
