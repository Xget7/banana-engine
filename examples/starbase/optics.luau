local RunService = game:GetService("RunService")
local lighting = game:GetService("Lighting")
local vehicle = workspace:WaitForChild("Vehicle")
local room = workspace:WaitForChild("Celebration")
local booster = workspace:WaitForChild("Booster"):WaitForChild("Origin")
local ship = workspace:WaitForChild("Orbiter"):WaitForChild("Origin")
local near = workspace:WaitForChild("NearArm"):WaitForChild("Saddle")
local saddle = workspace:WaitForChild("FarArm"):WaitForChild("Saddle")
local last, relight, trim, hotStage = -1, -10, -10, -10
local priorTake
local banks =
  { "BellSolo", "BellPair", "BellTrim", "BellInner", "BellOuter", "ShipBell", "VacuumBell" }
local readings = table.create(2 * #banks)
local function combustion()
  for i, name in ipairs(banks) do
    local a = vehicle:GetAttribute(name) or Vector3.zero
    local exhaust = vehicle:GetAttribute(name .. "Wake") or Vector3.zero
    readings[i] = string.format(" %.5f %.5f %.5f", a.X, a.Y, a.Z)
    readings[#banks + i] = string.format(" %.5f %.5f %.5f", exhaust.X, exhaust.Y, exhaust.Z)
  end
  local air = vehicle:GetAttribute("Airflow")
  if air then
    local wind = vehicle:GetAttribute("RelativeWind") or Vector3.zero
    readings[2 * #banks + 1] = string.format(
      " %.4f %.2f %.7f %.4f %.5f %.3f %.3f %.3f %.7f",
      air.X,
      air.Y,
      air.Z,
      vehicle:GetAttribute("Downrange") or 0,
      vehicle:GetAttribute("Playback") or 0,
      wind.X,
      wind.Y,
      wind.Z,
      vehicle:GetAttribute("SkinHeat") or 0
    )
  else
    readings[2 * #banks + 1] = nil
  end
  local port = vehicle:GetAttribute("JetPort")
  if port then
    local p, n = port.Position, port.LookVector
    return table.concat(readings)
      .. string.format(
        " %.5f %.5f %.5f %.4f %.6f %.6f %.6f",
        p.X,
        p.Y,
        p.Z,
        vehicle:GetAttribute("JetDuration"),
        n.X,
        n.Y,
        n.Z
      )
  end
  return table.concat(readings)
end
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
  if room:GetAttribute("Active") then
    print("StarbaseInterior")
    return
  end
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
  local take = vehicle:GetAttribute("Take")
  if t < last or take ~= priorTake then
    priorTake = take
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
  local live = vehicle:GetAttribute("Live")
  local jet = vehicle:GetAttribute("JetAt") or -10
  local bank = live and vehicle:GetAttribute("Bank") or 0
  local mission = vehicle:GetAttribute("MissionTime") or 0
  if live then
    relight = mission > 367.6 and 24.7 or -10
    trim = mission >= (bank == 4 and 373.54 or 387.25) and (bank == 4 and 29.04 or 36.21) or -10
    hotStage = mission > 142.05 and 14.52 or -10
  end
  local swivel = vehicle:GetAttribute("Gimbal") or Vector3.zero
  local track = live and camera.CameraType == Enum.CameraType.Scriptable
  print(
    string.format(
      "StarbaseLens %.5f %.4f %.4f %d %.4f %s %s %s %.4f %.4f %.4f %d %.5f %.5f %.5f %.5f %.5f %d %.4f %.4f %.5f %.7f %.7f %.7f %s %s %.3f %.5f %.5f %d %.7f %.7f%s",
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
      jet,
      vehicle:GetAttribute("JetSide") or 0,
      vehicle:GetAttribute("CenterPower") or 0,
      vehicle:GetAttribute("VacuumPower") or 0,
      saddle.Position.Y + saddle.Size.Y * 0.5,
      sun.X,
      sun.Y,
      sun.Z,
      basis(near),
      basis(saddle),
      track and vehicle:GetAttribute("Altitude") or -1,
      live or 0,
      mission,
      bank,
      swivel.X,
      swivel.Z,
      vehicle:GetAttribute("BellPair") and combustion() or ""
    )
  )
end)
