local event = Instance.new("BindableEvent")
event.Name = "Launch"
event.Parent = game:GetService("ServerStorage")
workspace:SetAttribute("Holding", true)
local generation = 0
event.Event:Connect(function(cinema, scene, onboard)
  if cinema == true then
    generation += 1
    workspace:SetAttribute("OnboardAudio", onboard == true)
    workspace:SetAttribute("Chapter", type(scene) == "string" and scene or "starbase")
    workspace:SetAttribute("Take", generation)
  end
  workspace:SetAttribute("Holding", false)
end)
