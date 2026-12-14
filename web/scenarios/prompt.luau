-- Stands the player at the data crate's prompt and reports what the prompt service does.
local player = game:GetService("Players").LocalPlayer
local service = game:GetService("ProximityPromptService")
local target
for _, prompt in workspace.Gameplay.GP_Intake:GetDescendants() do
  if prompt:IsA("ProximityPrompt") and prompt.Enabled and prompt.Parent:IsA("Attachment") then
    target = prompt
    break
  end
end
service.PromptShown:Connect(function(prompt)
  print("PROMPT shown", prompt:GetFullName())
end)
service.PromptTriggered:Connect(function(prompt, who)
  print("PROMPT triggered", prompt:GetFullName(), who == player)
end)
player:GetAttributeChangedSignal("Data"):Connect(function()
  print("PROMPT data", player:GetAttribute("Data"))
end)
player.Character.HumanoidRootPart.CFrame =
  CFrame.new(target.Parent.WorldPosition + Vector3.new(0, 1, 4))
print(
  "PROMPT at",
  target:GetFullName(),
  target.KeyboardKeyCode.Name,
  target.HoldDuration,
  workspace.CurrentCamera.ViewportSize
)
