--! client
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
refused("http.GetAsync", "Http requests can only be executed by game server", function() return HttpService:GetAsync("https://example.com/") end)
refused("http.PostAsync", "Http requests can only be executed by game server", function() return HttpService:PostAsync("https://example.com/", "body") end)
refused("http.RequestAsync", "Http requests can only be executed by game server", function() return HttpService:RequestAsync({ Url = "https://example.com/", Method = "GET" }) end)
log("checked", checked, "failed", failed)
