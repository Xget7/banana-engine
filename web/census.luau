-- What a place holds, a line an instance: where it is, what it is and, for a part, how it is built.
-- A probe (roblox.mjs): it runs where the place stands still, on Roblox as a Luau task and in the tab, and
-- returns its lines. The two lists are the same when both engines read the place file the same way.
local services = {
  "Workspace",
  "Lighting",
  "MaterialService",
  "ReplicatedFirst",
  "ReplicatedStorage",
  "ServerScriptService",
  "ServerStorage",
  "StarterGui",
  "StarterPack",
  "StarterPlayer",
  "Teams",
  "SoundService",
  "TextChatService",
}
-- Two decimals, and no minus sign on a zero.
local function num(n: number): string
  local rounded = math.round(n * 100) / 100
  return tostring(if rounded == 0 then 0 else rounded)
end
local function vec(v: Vector3): string
  return `{num(v.X)},{num(v.Y)},{num(v.Z)}`
end
-- Which way a part faces is told by two of its axes: angles have more than one way to say the same turn.
local function part(p: BasePart): string
  local c, frame = p.Color, p.CFrame
  return ` size {vec(p.Size)} at {vec(frame.Position)} looks {vec(frame.LookVector)} up {vec(
    frame.UpVector
  )}` .. ` color {math.round(c.R * 255)},{math.round(c.G * 255)},{math.round(c.B * 255)} {p.Material.Name}` .. ` anchored {p.Anchored} collide {p.CanCollide} transparency {num(
    p.Transparency
  )}`
end
local lines = {}
local function add(instance: Instance)
  local line = `{instance:GetFullName()} [{instance.ClassName}]`
  if instance:IsA("BasePart") then
    -- A property one engine doesn't have shows as a line the other doesn't say.
    local ok, detail = pcall(part, instance)
    line ..= if ok then detail else " ?"
  end
  table.insert(lines, line)
end
for _, name in services do
  local service = game:FindService(name)
  if service then
    add(service)
    for _, descendant in service:GetDescendants() do
      add(descendant)
    end
  end
end
table.sort(lines)
return lines
