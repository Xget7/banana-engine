local function part(name, size, pos, color)
  local p = Instance.new("Part")
  p.Name = name
  p.Anchored = true
  p.Size = size
  p.Position = pos
  p.Color = color
  p.Material = Enum.Material.SmoothPlastic
  p.Parent = workspace
  return p
end

local function berth(id)
  local side = if id <= 32 then 1 else -1
  local slot = (id - 1) % 32
  return Vector3.new((slot % 8 - 3.5) * 20, 1, side * (22 + slot // 8 * 21)), side
end

local function target(id)
  return (id - 1 + 32) % 64 + 1
end

local sea =
  part("Sea", Vector3.new(1400, 2, 1400), Vector3.new(0, -1, 0), Color3.fromRGB(20, 97, 132))
local steel = Color3.fromRGB(43, 57, 76)
local white = Color3.fromRGB(231, 223, 197)
local gold = Color3.fromRGB(255, 196, 61)
local shots, hulls, orders = {}, {}, {}
for id = 1, 64 do
  local pos, side = berth(id)
  local paint = if side == 1 then Color3.fromRGB(45, 189, 183) else Color3.fromRGB(238, 78, 47)
  hulls[id] = part("Hull" .. id, Vector3.new(6, 2, 15), pos, steel)
  hulls[id]:SetAttribute("HP", 100)
  part("Deck", Vector3.new(5.8, 0.7, 14), pos + Vector3.new(0, 1, 0), paint)
  part("Cabin", Vector3.new(4, 2.5, 5), pos + Vector3.new(0, 2.5, side * 2), white)
  part("Bridge", Vector3.new(4.2, 1, 2), pos + Vector3.new(0, 3.9, side), steel)
  part("Stack", Vector3.new(1.5, 2, 1.5), pos + Vector3.new(0, 4, side * 3), paint)
  part("Turret", Vector3.new(2.4, 1.4, 2.4), pos + Vector3.new(0, 2, -side * 4), white)
  part("Gun", Vector3.new(0.6, 0.6, 4), pos + Vector3.new(0, 2.4, -side * 6), steel)
  local shot = part("Shot", Vector3.new(0.9, 0.9, 2.8), pos, gold)
  shot.CanCollide = false
  shot.Material = Enum.Material.Neon
  shots[id] = shot
end

local fire = Instance.new("RemoteEvent")
fire.Name = "Fire"
fire.Parent = workspace
fire.OnServerEvent:Connect(function(player, enemy)
  local id = player.UserId
  assert(enemy == target(id) and not orders[id])
  assert(sea.Transparency == 0)
  orders[id] = enemy
  fire:FireClient(player, id)
end)

local solo = #game.Players:GetPlayers() == 1
local tick = 0
game:GetService("RunService").Heartbeat:Connect(function()
  tick += 1
  for id, shot in shots do
    local enemy = orders[id]
    if not enemy and solo then
      enemy = target(id)
    end
    if enemy then
      local t = ((tick + id) % 8) / 7
      local start, side = berth(id)
      start += Vector3.new(0, 2.4, -side * 8)
      local hit = hulls[enemy]
      shot.Position = start:Lerp(hit.Position, t) + Vector3.new(0, 48 * t * (1 - t), 0)
      if t == 1 then
        hit:SetAttribute("HP", hit:GetAttribute("HP") - 1)
        hit.Color = gold
      elseif t == 0 then
        hit.Color = steel
      end
    end
  end
end)
