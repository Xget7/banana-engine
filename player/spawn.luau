local players = game:GetService("Players")
-- BananaEngine has no spawn. Keep any authored spawns and their rules.
if not workspace:FindFirstChildWhichIsA("SpawnLocation", true) then
  local hit = workspace:Raycast(Vector3.new(320, 900, 2500), Vector3.new(0, -830, 0))
  local center = Vector3.new(320, hit and hit.Position.Y or 421.83, 2500)
  local gold = Color3.fromRGB(255, 221, 25)
  local slate = Color3.fromRGB(31, 37, 50)
  local function block(class, name, size, offset, color, angle)
    local b = Instance.new(class)
    b.Name = name
    b.Anchored = true
    b.Size = size
    b.Color = color
    b.Material = Enum.Material.SmoothPlastic
    b.CFrame = CFrame.new(center + offset) * CFrame.Angles(0, angle or 0, 0)
    b.CanCollide = class == "SpawnLocation"
    if b.CanCollide then
      b.Neutral = true
      b.Enabled = true
      b.Duration = 0
    end
    b.Parent = workspace
    return b
  end
  block("SpawnLocation", "ClearviewSpawn", Vector3.new(10, 0.24, 10), Vector3.new(0, 0.1, 0), gold)
  block("Part", "SpawnInset", Vector3.new(9.45, 0.04, 9.45), Vector3.new(0, 0.235, 0), slate)
  for i = 0, 3 do
    local a = math.pi * i / 2
    local x, z = math.sin(a), math.cos(a)
    block(
      "Part",
      "SpawnMark",
      Vector3.new(2.4, 0.04, 0.6),
      Vector3.new(x * 2.45, 0.27, z * 2.45),
      gold,
      a
    )
  end
  players.CharacterAutoLoads = true
end
players.RespawnTime = 3
local function watch(character)
  local humanoid = character:WaitForChild("Humanoid")
  humanoid.Died:Once(function()
    print("BARE CITY_DIED")
  end)
end
local p = players:GetPlayers()[1]
p.CharacterAdded:Connect(watch)
if p.Character then
  task.spawn(watch, p.Character)
end

local reset = Instance.new("RemoteEvent")
reset.Name = "CityRespawn"
reset.OnServerEvent:Connect(function(sender, character)
  if sender ~= p or not character or character ~= sender.Character then
    return
  end
  local humanoid = character:FindFirstChildOfClass("Humanoid")
  if humanoid and humanoid.Health > 0 then
    humanoid.Health = 0
  end
end)
reset.Parent = game:GetService("ReplicatedStorage")
