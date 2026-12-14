local uis = game:GetService("UserInputService")
local player = game:GetService("Players").LocalPlayer
local held, jump = {}, false
game:GetService("ContextActionService"):BindAction("traceW", function(_, state)
  print("CAS", state.Name)
  return Enum.ContextActionResult.Pass
end, false, Enum.KeyCode.W)
uis.InputBegan:Connect(function(i, used)
  print("began", i.KeyCode.Name, used, #uis:GetKeysPressed())
  if used then
    return
  end
  held[i.KeyCode.Name] = 1
  if i.KeyCode == Enum.KeyCode.Space then
    jump = true
  end
end)
uis.InputEnded:Connect(function(i)
  held[i.KeyCode.Name] = nil
  print("ended", i.KeyCode.Name, #uis:GetKeysPressed())
end)
local checked = false
game
  :GetService("RunService")
  :BindToRenderStep("local-walk", Enum.RenderPriority.Input.Value, function()
    local c = player.Character
    local h = c and c:FindFirstChildOfClass("Humanoid")
    local root = c and c:FindFirstChild("HumanoidRootPart")
    if not h or not root then
      return
    end
    local v = Vector3.new((held.D or 0) - (held.A or 0), 0, (held.S or 0) - (held.W or 0))
    h:Move(if v.Magnitude > 1 then v.Unit else v, false)
    if jump then
      h.Jump = true
      jump = false
    end
    local cam = workspace.CurrentCamera
    if cam then
      cam.CameraType = Enum.CameraType.Scriptable
      cam.CFrame = CFrame.lookAt(root.Position + Vector3.new(0, 7, 13), root.Position)
      if not checked then
        print("camera", tostring(cam.CFrame.Position))
        checked = true
      end
    end
  end)
