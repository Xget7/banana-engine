local run = game:GetService("RunService")
local event = Instance.new("BindableEvent")
event.Name = "Launch"
event.Parent = game:GetService("ServerStorage")
workspace:SetAttribute("Holding", true)
event.Event:Once(function(cinema)
  workspace.Celebration:SetAttribute("Cinema", cinema == true)
  if cinema then
    local duration = 6
    local elapsed = 0
    while elapsed < duration do
      workspace:SetAttribute("Flyover", elapsed / duration)
      elapsed += run.Heartbeat:Wait()
    end
    workspace:SetAttribute("Flyover", nil)
  end
  workspace:SetAttribute("Holding", false)
end)
