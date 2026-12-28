local __log = log
local function log(first, ...)
	local s = tostring(first)
	if s == "done" or s == "ABORT" or s == "ERROR" or string.find(s, "^BE%-") then __log(first, ...) else __log("BE-407", first, ...) end
end
local RunService = game:GetService("RunService")
local V = Vector3.new
local owned = {}
local function make(class, parent, props)
  local made = Instance.new(class)
  owned[#owned + 1] = made
  for key, value in props or {} do
    made[key] = value
  end
  made.Parent = parent
  return made
end
local function num(x)
  return string.format("%.3f", x)
end
local function vec(v)
  return num(v.X) .. "," .. num(v.Y) .. "," .. num(v.Z)
end
local function block(at, props)
  local part = make("Part", nil, { Size = V(2, 2, 2), CanCollide = false, CFrame = CFrame.new(at), CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0) })
  for key, value in props or {} do
    part[key] = value
  end
  part.Parent = workspace
  return part
end
local function hook(part, frame)
  return make("Attachment", part, { CFrame = frame or CFrame.identity })
end
local function float(part)
  make("VectorForce", part, { Attachment0 = hook(part), RelativeTo = Enum.ActuatorRelativeTo.World, ApplyAtCenterOfMass = true, Force = V(0, part:GetMass() * workspace.Gravity, 0) })
  return part
end
local at = V(3000, 600, 3000)
local slot = 0
local function read(label, size, turn, floor)
  slot += 1
  local where = at + V(slot * 60, 0, 0)
  local made = floor(where)
  local root = block(where, { Anchored = true, Size = size, CFrame = CFrame.new(where) * turn })
  local sensor = make("ControllerPartSensor", root, { SearchDistance = 8 })
  local part = sensor.SensedPart
  log(label, part ~= nil, part and vec(sensor.HitFrame.Position - where) or "none", vec(sensor.HitNormal))
  made:Destroy()
  root:Destroy()
end
local function pin(x, z, depth)
  return function(where)
    local top = where + V(x, -depth, z)
    return block(top - V(0, 1, 0), { Anchored = true, CanCollide = true, Size = V(0.05, 2, 0.05) })
  end
end
local function edge(x, z, wide, long)
  return function(where)
    local top = where + V(x, -4, z)
    return block(top - V(0, 1, 0), { Anchored = true, CanCollide = true, Size = V(wide, 2, long) })
  end
end
for _, size in { V(4, 2, 3), V(3, 1, 5), V(2, 3, 2), V(5, 2, 2) } do
  local named = "size " .. size.X .. " " .. size.Y .. " " .. size.Z
  for _, long in { 0.05, 0.14 } do
    for _, mid in { 0, 0.02, -0.02, 0.09, -0.09, 0.22, -0.22 } do
      for _, c in { 0.45, -0.45 } do
        read(named .. " edge 0.05 " .. long .. " at " .. c .. " " .. mid, size, CFrame.identity, edge(c, mid, 0.05, long))
        read(named .. " edge " .. long .. " 0.05 at " .. mid .. " " .. c, size, CFrame.identity, edge(mid, c, long, 0.05))
      end
    end
  end
end
for i = #owned, 1, -1 do
  pcall(function()
    owned[i]:Destroy()
  end)
end
log("done")
