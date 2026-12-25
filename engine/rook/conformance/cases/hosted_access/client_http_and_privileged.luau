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
probe("http.RequestInternal", function() return HttpService:RequestInternal() end)
probe("http.JSONEncode", function() return HttpService:JSONEncode({ a = 1 }) end)
probe("http.JSONDecode", function() return HttpService:JSONDecode('{"a":1}').a end)
probe("http.JSONEncodeAsync", function() return HttpService:JSONEncodeAsync({ a = 1 }) end)
probe("http.GenerateGUID", function() return #HttpService:GenerateGUID(false) end)
probe("http.UrlEncode", function() return HttpService:UrlEncode("a b") end)
probe("http.GetSecret", function() return HttpService:GetSecret("hosted_access") end)
local HttpRbxApiService = game:GetService("HttpRbxApiService")
probe("rbxapi.GetAsync", function() return HttpRbxApiService:GetAsync() end)
probe("rbxapi.RequestLimitedAsync", function() return HttpRbxApiService:RequestLimitedAsync() end)
