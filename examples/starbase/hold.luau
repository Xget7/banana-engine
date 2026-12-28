local event = Instance.new("BindableEvent")
event.Name = "Launch"
event.Parent = game:GetService("ServerStorage")
workspace:SetAttribute("Holding", true)
event.Event:Connect(function()
  workspace:SetAttribute("Holding", false)
end)
