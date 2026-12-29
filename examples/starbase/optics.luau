local RunService = game:GetService("RunService")
local lighting = game:GetService("Lighting")
local vehicle = workspace:WaitForChild("Vehicle")
local booster = workspace:WaitForChild("Booster"):WaitForChild("Origin")
local ship = workspace:WaitForChild("Orbiter"):WaitForChild("Origin")
local near = workspace:WaitForChild("NearArm"):WaitForChild("Saddle")
local saddle = workspace:WaitForChild("FarArm"):WaitForChild("Saddle")
local last, relight, trim, hotStage = -1, -10, -10, -10
local function basis(part)
  local cf = part.CFrame
  local p, u, x = cf.Position, cf.UpVector, cf.RightVector
  return string.format(
    "%.5f %.5f %.5f %.7f %.7f %.7f %.7f %.7f %.7f",
    p.X,
    p.Y,
    p.Z,
    u.X,
    u.Y,
    u.Z,
    x.X,
    x.Y,
    x.Z
  )
end
RunService:BindToRenderStep("StarbaseLens", 1200, function()
  local camera = workspace.CurrentCamera
  local t = vehicle:GetAttribute("Time") or 0
  local travel = workspace:GetAttribute("Flyover")
  local p = vehicle:GetAttribute("Power") or 0
  local count = vehicle:GetAttribute("ActiveRaptors") or 0
  local thrust = vehicle:GetAttribute("ShipPower") or 0
  local center = vehicle:GetAttribute("Ring1") or 0
  local middle = vehicle:GetAttribute("Ring2") or 0
  local outer = vehicle:GetAttribute("Ring3") or 0
  local failure = vehicle:GetAttribute("Mode") == "out" and t >= 27.65 and 1 or 0
  if t < last then
    relight, trim, hotStage = -10, -10, -10
  end
  last = t
  if thrust > 0 and hotStage < 0 then
    hotStage = t
  end
  if t > 23 and count >= 9 and relight < 0 then
    relight = t
  end
  if relight > 0 and count > 0 and count <= 3 and trim < 0 then
    trim = t
  end
  local sun = lighting:GetSunDirection()
  local stop = vehicle:GetAttribute("Cutoff") or -10
  print(
    string.format(
      "StarbaseLens %.5f %.4f %.4f %d %.4f %s %s %s %.4f %.4f %.4f %d %.5f %.5f %.5f %.5f %.5f %d %.4f %.4f %.5f %.7f %.7f %.7f %s %s",
      travel and math.min(-0.001, (travel - 1) * 6) or t,
      p,
      thrust,
      count,
      camera.FieldOfView,
      basis(camera),
      basis(booster),
      basis(ship),
      center,
      middle,
      outer,
      failure,
      relight,
      trim,
      hotStage,
      stop,
      vehicle:GetAttribute("JetAt") or -10,
      vehicle:GetAttribute("JetSide") or 0,
      vehicle:GetAttribute("CenterPower") or 0,
      vehicle:GetAttribute("VacuumPower") or 0,
      saddle.Position.Y + saddle.Size.Y * 0.5,
      sun.X,
      sun.Y,
      sun.Z,
      basis(near),
      basis(saddle)
    )
  )
end)
