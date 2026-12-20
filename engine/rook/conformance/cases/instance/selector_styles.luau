--! client
local screen = Instance.new("ScreenGui")
local ok, problem = pcall(function()
  local panel = Instance.new("Frame", screen)
  local title = Instance.new("TextLabel", panel)
  title.Name = "Heading"
  title:SetAttribute("Rank", 2)
  Instance.new("TextLabel", screen).Name = "Heading"
  local selected = screen:QueryDescendants("Frame > TextLabel#Heading[$Rank = 2]")
  log("selection", #selected, selected[1] == title, #screen:QueryDescendants("TextLabel, #Heading"))
  local invalid = pcall(function()
    screen:QueryDescendants("Frame[")
  end)
  log("invalid selector accepted", invalid)
  local sheet = Instance.new("StyleSheet", screen)
  Instance.new("StyleLink", screen).StyleSheet = sheet
  local rule = Instance.new("StyleRule", sheet)
  rule.Selector = "Frame"
  local calls = 0
  local signal = panel:GetStyledPropertyChangedSignal("Rotation")
  local connection = signal:Connect(function()
    calls += 1
  end)
  local function observe(label)
    task.wait(0.1)
    log(
      label,
      panel.Rotation,
      panel:GetStyled("Rotation"),
      panel:IsPropertyModified("Rotation"),
      calls
    )
  end
  rule:SetProperty("Rotation", 15)
  observe("styled")
  panel.Rotation = 25
  rule:SetProperty("Rotation", 35)
  observe("overridden")
  panel:ResetPropertyToDefault("Rotation")
  observe("reset")
  rule:SetProperty("Rotation", 30)
  rule:SetProperty("Rotation", 45)
  rule:SetProperty("Rotation", nil)
  observe("batched writes")
  connection:Disconnect()
  rule:SetProperty("Rotation", 10)
  observe("disconnected")
end)
screen:Destroy()
if not ok then
  error(problem)
end
