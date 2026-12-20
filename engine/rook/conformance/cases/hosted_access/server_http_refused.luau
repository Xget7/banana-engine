-- HttpService on a game server: script HTTP is refused, the local JSON,
-- GUID and URL helpers still work. No URL is fetched.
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
probe("http.JSONEncode", function() return HttpService:JSONEncode({ a = 1 }) end)
probe("http.JSONDecode", function() return HttpService:JSONDecode('{"a":1}').a end)
probe("http.GenerateGUID", function() return #HttpService:GenerateGUID(false) end)
probe("http.UrlEncode", function() return HttpService:UrlEncode("a b") end)
