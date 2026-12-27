local screen = Instance.new("ScreenGui", workspace)
local panel = Instance.new("Frame", screen)
local title = Instance.new("TextLabel", panel)
title.Name = "Heading"
title:SetAttribute("Rank", 2)
local sibling = Instance.new("TextLabel", screen)
sibling.Name = "Heading"
local hits = screen:QueryDescendants("Frame > TextLabel#Heading[$Rank = 2]")
assert(#hits == 1 and hits[1] == title, "selector included the wrong branch")
local combined = screen:QueryDescendants("TextLabel, #Heading")
local counts = {}
for _, item in ipairs(combined) do
  counts[item] = (counts[item] or 0) + 1
end
assert(#combined == 4 and counts[title] == 2 and counts[sibling] == 2)
assert(not pcall(function()
  screen:QueryDescendants("Frame[")
end))
assert(not panel:IsPropertyModified("Rotation"))
local sheet = Instance.new("StyleSheet", screen)
local link = Instance.new("StyleLink", screen)
link.StyleSheet = sheet
local rule = Instance.new("StyleRule", sheet)
rule.Selector = "Frame"
local signal = panel:GetStyledPropertyChangedSignal("Rotation")
assert(signal == panel:GetStyledPropertyChangedSignal("Rotation"))
local calls = 0
local listener = signal:Connect(function()
  calls += 1
end)
rule:SetProperty("Rotation", 15)
task.wait(0.1)
assert(panel:GetStyled("Rotation") == 15 and panel.Rotation == 0)
assert(calls == 1 and not panel:IsPropertyModified("Rotation"))
panel.Rotation = 25
rule:SetProperty("Rotation", 35)
task.wait(0.1)
assert(panel:IsPropertyModified("Rotation") and panel:GetStyled("Rotation") == 25)
panel:ResetPropertyToDefault("Rotation")
task.wait(0.1)
assert(not panel:IsPropertyModified("Rotation") and panel:GetStyled("Rotation") == 35)
local beforeBurst = calls
rule:SetProperty("Rotation", 30)
rule:SetProperty("Rotation", 45)
rule:SetProperty("Rotation", nil)
task.wait(0.1)
assert(calls == beforeBurst + 1 and panel:GetStyled("Rotation") == 0, "style pass did not report the final change once")
listener:Disconnect()
local before = calls
rule:SetProperty("Rotation", 10)
task.wait(0.1)
assert(calls == before and panel:GetStyled("Rotation") == 10)
assert(not pcall(function()
  panel:GetStyled("RobloxLocked")
end))
screen:Destroy()
return true
