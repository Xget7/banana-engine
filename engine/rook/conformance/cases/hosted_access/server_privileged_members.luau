-- A game server script asking for privileged members. RobloxScript,
-- Plugin and LocalUser members must be denied by capability, never run.
local function probe(label, f)
    local ok, value = pcall(f)
    if ok then
        log(label, "OK", typeof(value), tostring(value))
    else
        log(label, "ERR", (tostring(value):gsub("^[^:]*:%d+: ", "")))
    end
end
probe("rbxapi.GetAsync", function() return game:GetService("HttpRbxApiService"):GetAsync() end)
probe("rbxapi.RequestLimitedAsync", function() return game:GetService("HttpRbxApiService"):RequestLimitedAsync() end)
probe("http.RequestInternal", function() return game:GetService("HttpService"):RequestInternal() end)
probe("http.JSONEncodeAsync", function() return game:GetService("HttpService"):JSONEncodeAsync({ a = 1 }) end)
probe("http.GetSecret", function() return game:GetService("HttpService"):GetSecret("hosted_access") end)
probe("log.ExecuteScript", function() return game:GetService("LogService"):ExecuteScript("print(1)") end)
probe("scriptcontext.SetTimeout", function() return game:GetService("ScriptContext"):SetTimeout(1) end)
probe("stats.GetBrowserTrackerId", function() return game:GetService("Stats"):GetBrowserTrackerId() end)
probe("players.Chat", function() return game:GetService("Players"):Chat("hello") end)
probe("insert.LoadLocalAsset", function() return game:GetService("InsertService"):LoadLocalAsset("asset") end)
probe("asset.DeserializeInstance", function() return game:GetService("AssetService"):DeserializeInstance("{}") end)
probe("teleport.Block", function() return game:GetService("TeleportService"):Block() end)
