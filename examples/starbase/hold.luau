local event = Instance.new("BindableEvent")
event.Name = "Launch"
event.Parent = game:GetService("ServerStorage")
workspace:SetAttribute("Holding", true)
event.Event:Connect(function(cinema)
  workspace.Celebration:SetAttribute("Cinema", cinema == true)
  workspace:SetAttribute("Holding", false)
end)
