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
local HttpService = game:GetService("HttpService")
refused("http.GetAsync", "can only be executed by game server", function() return HttpService:GetAsync("https://example.com/") end)
refused("http.PostAsync", "can only be executed by game server", function() return HttpService:PostAsync("https://example.com/", "body") end)
refused("http.RequestAsync", "can only be executed by game server", function() return HttpService:RequestAsync({ Url = "https://example.com/", Method = "GET" }) end)
log("checked", checked, "failed", failed)
