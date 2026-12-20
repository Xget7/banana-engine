local shared = SharedTable.new()
shared[0] = "first"
shared[4294967295] = "last"
for _, key in { -1, 0.5, 4294967296 } do
  assert(not pcall(function()
    shared[key] = "invalid"
  end), "accepted key " .. key)
end
assert(shared[0] == "first" and shared[4294967295] == "last", "aliased keys")
return true
