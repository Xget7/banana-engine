local target = V(100, 24, 0)
local lighting = game:GetService("Lighting")
lighting.Ambient = rgb(144, 158, 197)
lighting.OutdoorAmbient = rgb(158, 170, 193)
lighting.Brightness = 2
lighting.ClockTime = 14
local camera = workspace.CurrentCamera
camera.CameraType = Enum.CameraType.Scriptable
camera.FieldOfView = 31
local angles = {
  lights = { 3, V(4, 2.2, 13.5) },
  tree = { 3.35, V(6, 3.5, 14) },
  bench = { 1.5, V(4.8, 3.5, 8.5) },
  path = { 0.55, V(6.6, 8, 9) },
}
local view = angles[prop]
local look = target + V(0, view[1], 0)
camera.CFrame = CFrame.lookAt(look + view[2], look)
block(workspace, "Floor", V(80, 1, 80), CF(target - V(0, 0.5, 0)), rgb(32, 44, 76))
block(workspace, "Wall", V(80, 50, 1), CF(target + V(0, 16, -8)), rgb(25, 34, 61))
local function make(name, x, y, z, sx, sy, sz, tint, neon)
  return block(workspace, name, V(sx, sy, sz), CF(target + V(x, y, z)), tint, neon)
end
for step = 1, 4 do
  recipes[prop](step, make, false)
end
print("STAGE READY")
