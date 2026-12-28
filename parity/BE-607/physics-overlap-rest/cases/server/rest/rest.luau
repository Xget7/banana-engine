local RunService = game:GetService("RunService")
local SERVER = RunService:IsServer()
local V = Vector3.new
local owned = {}
local function make(class, parent, props)
  local object = Instance.new(class)
  for key, value in props or {} do
    object[key] = value
  end
  object.Parent = parent
  table.insert(owned, object)
  return object
end
local function num(x, digits)
  local text = string.format("%." .. (digits or 3) .. "f", x)
  if string.match(text, "^%-0%.?0*$") then
    text = string.sub(text, 2)
  end
  return text
end
local series, order = {}, {}
local function record(label, value)
  if not series[label] then
    series[label] = {}
    table.insert(order, label)
  end
  table.insert(series[label], value)
end
local origin = V(-5200, 800, -4100)
local rigs = {}
local function part(at, size, anchored, name)
  local p = make("Part", nil, { Name = name, Size = size, Anchored = anchored, CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0, 1, 1), CFrame = CFrame.new(at) })
  p.Parent = workspace
  if not anchored and SERVER then
    p:SetNetworkOwner(nil)
  end
  return p
end
local function rig(label, depth, how)
  local n = #rigs
  local at = origin + V((n % 6) * 40, 0, math.floor(n / 6) * 40)
  local floor = part(at, V(16, 1, 16), true, "Floor")
  table.insert(rigs, { label = label, depth = depth, how = how, at = at, floor = floor })
end
for _, depth in { 0.001, 0.008, 0.015, 0.025, 0.03, 0.04, 0.05, 0.06, 0.2, 1 } do
  rig("new " .. depth, depth, "new")
end
rig("flush 0.05", 0.05, "flush")
rig("moved 0.03", 0.03, "moved")
rig("moved 0.2", 0.2, "moved")
rig("stack 0.05", 0.05, "stack")
for _, one in rigs do
  local at = one.at
  local y = 1.5 - one.depth
  if one.how == "new" then
    one.a = part(at + V(0, y, 0), V(2, 2, 2), false, "A")
  elseif one.how == "flush" then
    one.a = part(at + V(0, y, 0), V(2, 2, 2), false, "A")
    one.b = part(at + V(2, y, 0), V(2, 2, 2), false, "B")
  elseif one.how == "stack" then
    one.a = part(at + V(0, y, 0), V(2, 2, 2), false, "A")
    one.b = part(at + V(0, y + 2 - one.depth, 0), V(2, 2, 2), false, "B")
  else
    one.a = part(at + V(0, 6, 0), V(2, 2, 2), true, "A")
  end
end
for _, one in rigs do
  if one.how == "moved" then
    one.a.Anchored = false
    if SERVER then
      one.a:SetNetworkOwner(nil)
    end
    one.a.CFrame = CFrame.new(one.at + V(0, 1.5 - one.depth, 0))
  end
end
local function touching(p)
  local names = {}
  for _, other in p:GetTouchingParts() do
    table.insert(names, other.Name)
  end
  table.sort(names)
  return table.concat(names, ",")
end
local function sample(tag)
  for _, one in rigs do
    local deep = 1.5 - (one.a.Position.Y - one.at.Y)
    record(one.label .. " a", num(deep, 3))
    if one.b then
      local rise = one.b.Position.Y - one.a.Position.Y
      record(one.label .. " b", one.how == "stack" and num(2 - rise, 3) or num(1.5 - (one.b.Position.Y - one.at.Y), 3))
    end
    if tag == 300 then
      record(one.label .. " touching", touching(one.a))
    end
  end
end
local frame = 0
for _, tag in { 1, 30, 120, 300 } do
  while frame < tag do
    RunService.Heartbeat:Wait()
    frame += 1
  end
  sample(tag)
end
for _, one in rigs do
  one.a.AssemblyLinearVelocity = V(0, 6, 0)
end
for _ = 1, 180 do
  RunService.Heartbeat:Wait()
end
sample("hopped")
for _, label in order do
  log("BE-407 rest", label, table.concat(series[label], " "))
end
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
log("done")
