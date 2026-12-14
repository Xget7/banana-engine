-- Only the client owns the camera and projects controls for the local player.
local prev = {}
local builders = {}
local blocked, nextCheck = {}, {}
local clock = 0
local params = RaycastParams.new()
local player = game.Players.LocalPlayer
-- Text and controls live in the editor at display resolution. Only the
-- selection outline and the space above it belong to the game camera.
local update = Instance.new("BindableEvent")
update.Name = "CrewDetails"
update.Parent = player:WaitForChild("PlayerGui")
local outline
update.Event:Connect(function(index, height)
  local model = builders[index]
  player:SetAttribute("CardOwner", index)
  player:SetAttribute("CardHeight", height)
  if outline and outline.Adornee ~= model then
    outline:Destroy()
    outline = nil
  end
  if not model or outline then
    return
  end
  outline = Instance.new("Highlight")
  outline.Name = "CrewHover"
  outline.Adornee = model
  outline.FillTransparency = 1
  outline.OutlineColor = Color3.fromRGB(255, 218, 88)
  outline.OutlineTransparency = 0.15
  outline.DepthMode = Enum.HighlightDepthMode.Occluded
  outline.Parent = model
end)

local function project(i, name, c)
  local m = builders[i]
  if not m or not m.Parent then
    local p = game.Players:FindFirstChild(name)
    m = p and p.Character
    builders[i] = m
  end
  if not m then
    return "-"
  end
  local head = m:FindFirstChild("Head")
  if not head then
    return "-"
  end
  local pos = head.Position
  local h, visible = c:WorldToViewportPoint(pos)
  if not visible or h.Z > 60 then
    return "-"
  end
  -- Keep the screen position current but bound the cost of visibility tests in large maps.
  if clock >= (nextCheck[i] or 0) then
    local origin = c.CFrame.Position
    params.FilterDescendantsInstances = { m, player.Character }
    blocked[i] = workspace:Raycast(origin, pos - origin, params) ~= nil
    nextCheck[i] = clock + 0.1
  end
  if blocked[i] then
    return "-"
  end
  local feet = c:WorldToViewportPoint(pos - Vector3.new(0, 4.55, 0))
  local badge = c:WorldToViewportPoint(pos + Vector3.new(0, 1.72, 0))
  return string.format("%.0f %.0f %.0f %.0f", h.X, h.Y, feet.Y, badge.Y)
end
local elapsed = 0
game:GetService("RunService").Heartbeat:Connect(function(dt)
  clock += dt
  elapsed += dt
  if elapsed < 0.016 then
    return
  end
  elapsed = 0
  local c = workspace.CurrentCamera
  if not c then
    return
  end
  for i, name in { [0] = "Alma", "Pip", "Reef" } do
    local value = project(i, name, c)
    if value ~= prev[i] then
      prev[i] = value
      print("CITY_ANCHOR " .. i .. " " .. value)
    end
  end
end)
