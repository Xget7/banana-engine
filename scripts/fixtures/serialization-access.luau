local service = game:GetService("SerializationService")
local part = Instance.new("Part")
local function denied(call)
  local ok, err = pcall(call)
  assert(not ok and string.find(tostring(err), "PluginOrOpenCloud", 1, true), tostring(err))
end
denied(function()
  service:SerializeInstancesAsync({ part })
end)
denied(function()
  service:DeserializeInstancesAsync(buffer.create(0))
end)
part:Destroy()
return true
