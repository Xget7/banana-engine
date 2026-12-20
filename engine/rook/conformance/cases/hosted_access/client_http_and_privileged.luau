--! client
-- Hosted HTTP helpers, privileged HTTP primitives and hosted answers on a
-- local script. Privileged members must be denied by capability; hosted
-- members must answer locally or refuse, never reach a site.
local function probe(label, f)
    local ok, value = pcall(f)
    if ok then
        log(label, "OK", typeof(value), tostring(value))
    else
        log(label, "ERR", (tostring(value):gsub("^[^:]*:%d+: ", "")))
    end
end
local HttpService = game:GetService("HttpService")
probe("http.GetAsync", function() return HttpService:GetAsync("https://example.com/") end)
probe("http.PostAsync", function() return HttpService:PostAsync("https://example.com/", "body") end)
probe("http.RequestAsync", function() return HttpService:RequestAsync({ Url = "https://example.com/", Method = "GET" }) end)
probe("http.RequestInternal", function() return HttpService:RequestInternal({ Url = "https://example.com/", Method = "GET" }) end)
probe("http.JSONEncode", function() return HttpService:JSONEncode({ a = 1 }) end)
probe("http.JSONDecode", function() return HttpService:JSONDecode('{"a":1}').a end)
probe("http.JSONEncodeAsync", function() return HttpService:JSONEncodeAsync({ a = 1 }) end)
probe("http.GenerateGUID", function() return #HttpService:GenerateGUID(false) end)
probe("http.UrlEncode", function() return HttpService:UrlEncode("a b") end)
probe("http.GetSecret", function() return HttpService:GetSecret("hosted_access") end)
local HttpRbxApiService = game:GetService("HttpRbxApiService")
probe("rbxapi.GetAsync", function() return HttpRbxApiService:GetAsync("assets/1/versions") end)
probe("rbxapi.RequestLimitedAsync", function() return HttpRbxApiService:RequestLimitedAsync({ Url = "https://example.com/", Method = "GET" }) end)
probe("text.FilterStringAsync", function()
    local result = game:GetService("TextService"):FilterStringAsync("hello there", 1)
    return result:GetNonChatStringForBroadcastAsync()
end)
probe("marketplace.UserOwnsGamePassAsync", function() return game:GetService("MarketplaceService"):UserOwnsGamePassAsync(1, 1) end)
probe("players.GetUserIdFromNameAsync", function() return game:GetService("Players"):GetUserIdFromNameAsync("hosted_access_nobody") end)
probe("policy.GetPolicyInfoForPlayerAsync", function() return game:GetService("PolicyService"):GetPolicyInfoForPlayerAsync(game.Players.LocalPlayer).AreAdsAllowed end)
