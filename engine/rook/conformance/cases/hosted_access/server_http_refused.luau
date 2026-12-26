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
local HttpService = game:GetService("HttpService")
refused("http.GetAsync", "HTTP requests are not enabled. Enable via Experience Settings", function() return HttpService:GetAsync("https://example.com/") end)
refused("http.PostAsync", "HTTP requests are not enabled. Enable via Experience Settings", function() return HttpService:PostAsync("https://example.com/", "body") end)
refused("http.RequestAsync", "HTTP requests are not enabled. Enable via Experience Settings", function() return HttpService:RequestAsync({ Url = "https://example.com/", Method = "GET" }) end)
local function works(label, expected, f)
    checked += 1
    local ok, value = pcall(f)
    if not ok or value ~= expected then
        failed += 1
        log("WRONG", label, ok, tostring(value))
    end
end
works("http.JSONEncode", '{"a":1}', function() return HttpService:JSONEncode({ a = 1 }) end)
works("http.JSONDecode", 1, function() return HttpService:JSONDecode('{"a":1}').a end)
works("http.GenerateGUID", 36, function() return #HttpService:GenerateGUID(false) end)
works("http.UrlEncode", "a%20b", function() return HttpService:UrlEncode("a b") end)
log("checked", checked, "failed", failed)
