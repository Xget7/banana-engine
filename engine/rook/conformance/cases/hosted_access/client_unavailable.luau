--! client
local checked, failed = 0, 0
local function refused(label, denial, f)
    checked += 1
    local ok, value = pcall(f)
    local got = tostring(value)
    log(label, if ok then "OK" else "ERR", got)
    if ok or not string.find(got, denial, 1, true) then
        failed += 1
        log("WRONG", label)
    end
end
local function declined(label, f)
    checked += 1
    local ok, value = pcall(f)
    log(label, if ok then "OK" else "ERR", tostring(value))
    if not ok or value ~= false then
        failed += 1
        log("WRONG", label)
    end
end
refused("GroupService.GetGroupInfoAsync", "is not available offline", function() return game:GetService("GroupService"):GetGroupInfoAsync(1) end)
refused("BadgeService.GetBadgeInfoAsync", "is not available offline", function() return game:GetService("BadgeService"):GetBadgeInfoAsync(1) end)
refused("MarketplaceService.GetProductInfo", "is not available offline", function() return game:GetService("MarketplaceService"):GetProductInfo(1) end)
declined("BadgeService.AwardBadge", function() return game:GetService("BadgeService"):AwardBadge(1, 1) end)
declined("BadgeService.AwardBadgeAsync", function() return game:GetService("BadgeService"):AwardBadgeAsync(1, 1) end)
log("checked", checked, "failed", failed)
