-- The add-on check's server side: an event the page fires, which prints what it was given.
local event = Instance.new("BindableEvent")
event.Name = "AddonCheck"
event.Event:Connect(function(...)
  local parts = {}
  for i = 1, select("#", ...) do
    local value = select(i, ...)
    parts[i] = typeof(value) .. ":" .. tostring(value)
  end
  print("ADDON fired " .. table.concat(parts, " "))
end)
event.Parent = game:GetService("ServerStorage")
print("ADDON server ran")
