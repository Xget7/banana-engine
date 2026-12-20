local service = game:GetService("DataStoreService")
if game:GetService("RunService"):IsClient() then
  assert(not pcall(function()
    service:GetDataStore("Probe")
  end), "client opened a server store")
  return true
end

local store = service:GetDataStore("Probe")
local large = 4294967313
assert(store:GetAsync("counter") == nil, "leaked session")
local version = store:SetAsync("counter", large, { 7, large })
local value, info = store:GetAsync("counter")
assert(value == large and info.Version == version, "lost value or version")
local ids = info:GetUserIds()
assert(ids[1] == 7 and ids[2] == large, "user ID truncated")
assert(store:IncrementAsync("counter", 1) == large + 1, "increment")
local calls = 0
local updated = store:UpdateAsync("counter", function(previous)
  calls += 1
  if calls == 1 then
    store:SetAsync("counter", previous + 10)
  end
  return previous + 1
end)
assert(calls == 2 and updated == large + 12, "stale update")
local ordered = service:GetOrderedDataStore("Probe")
ordered:SetAsync("low", 7)
ordered:SetAsync("high", large)
local page = ordered:GetSortedAsync(false, 2):GetCurrentPage()
assert(#page == 2 and page[1].key == "high" and page[1].value == large, "ordered keys")
assert(store:RemoveAsync("counter") == updated, "removed value")
assert(store:GetAsync("counter") == nil, "removed key still visible")
store:SetAsync("counter", 1)
return true
