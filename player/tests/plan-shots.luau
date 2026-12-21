local target = V(100, 24, 0)
local lighting = game:GetService("Lighting")
lighting.Ambient = rgb(144, 158, 197)
lighting.OutdoorAmbient = rgb(158, 170, 193)
lighting.Brightness = 2
lighting.ClockTime = 14
local camera = workspace.CurrentCamera
camera.CameraType = Enum.CameraType.Scriptable
camera.FieldOfView = 28
local directions = {
  lights = V(4, 3, 13),
  tree = V(6, 4, 14),
  bench = V(5, 4.2, 10),
  path = V(12, 10, 6.5),
}
block(workspace, "Floor", V(200, 1, 200), CF(target - V(0, 0.5, 0)), rgb(113, 143, 183))
block(workspace, "Wall", V(200, 100, 1), CF(target + V(0, 30, -12)), rgb(91, 119, 163))
local model = Instance.new("Model")
model.Parent = workspace
local function make(name, x, y, z, w, h, d, color, glow)
  return block(model, name, V(w, h, d), CF(target + V(x, y, z)), color, glow)
end
local event = Instance.new("BindableEvent")
event.Name = "PlanShot"
event.Parent = workspace
event.Event:Connect(function(kind, step)
  if step == 1 then
    model:ClearAllChildren()
  end
  recipes[kind](step, make, false)
  local bounds = model:GetBoundingBox()
  local center = bounds.Position
  local direction = directions[kind].Unit
  local view = CFrame.lookAt(center, center - direction)
  local scale = 0.84 * math.tan(math.rad(camera.FieldOfView / 2))
  local distance = 0
  for _, part in model:GetChildren() do
    for _, x in { -1, 1 } do
      for _, y in { -1, 1 } do
        for _, z in { -1, 1 } do
          local corner = part.Position + part.Size * V(x, y, z) / 2
          local p = view:PointToObjectSpace(corner)
          distance = math.max(distance, p.Z + math.max(math.abs(p.X) / 1.6, math.abs(p.Y)) / scale)
        end
      end
    end
  end
  camera.CFrame = CFrame.lookAt(center + direction * distance, center)
  print("PANEL READY")
end)
print("STAGE READY")
