local service = game:GetService("MemoryStoreService")
if game:GetService("RunService"):IsClient() then
  for _, method in { "GetHashMap", "GetQueue", "GetSortedMap" } do
    local ok, message = pcall(function()
      return service[method](service, "server")
    end)
    assert(not ok and string.find(tostring(message), "MemoryStoreService must be called from a Server.", 1, true), tostring(message))
  end
  return true
end

local map = service:GetHashMap("server")
local value = { items = { 5 } }
map:SetAsync("a", value, 60)
map:SetAsync("b", { items = { 6 } }, 60)
value.items[1] = 99
local listing = map:ListItemsAsync(1)
assert(listing:IsA("MemoryStoreHashMapPages") and not listing.IsFinished)
local first = listing:GetCurrentPage()[1]
first.value.items[1] = 7
assert(listing:GetCurrentPage()[1].value.items[1] == 5)
map:RemoveAsync("b")
listing:AdvanceToNextPageAsync()
assert(listing.IsFinished and listing:GetCurrentPage()[1].value.items[1] == 6)
assert(map:GetAsync("a").items[1] == 5)

local queue = service:GetQueue("server", 2)
queue:AddAsync("low", 60, 1)
queue:AddAsync("high", 60, 10)
local items, receipt = queue:ReadAsync(1, true, 0)
assert(items[1] == "high")
queue:RemoveAsync(receipt)
assert(queue:GetSizeAsync() == 1)

local sorted = service:GetSortedMap("server")
sorted:SetAsync("k1", "first", 60, 1)
sorted:SetAsync("k2", "second", 60, 2)
local top = sorted:GetRangeAsync(Enum.SortDirection.Descending, 1)
assert(#top == 1 and top[1].key == "k2" and top[1].value == "second")

local scores = game:GetService("DataStoreService"):GetOrderedDataStore("scores")
scores:SetAsync("abc", 1)
scores:SetAsync("def", 2)
local pages = scores:GetSortedAsync(true, 1)
assert(pages.ClassName == "DataStorePages" and not pages.IsFinished)
assert(pages:GetCurrentPage()[1].key == "abc")
pages:AdvanceToNextPageAsync()
assert(pages.IsFinished and pages:GetCurrentPage()[1].key == "def")
return true
