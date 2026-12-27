local terrain = workspace.Terrain
local x = if game:GetService("RunService"):IsServer() then -24 else 24
local low = Vector3.new(x, 80, 0)
local area = Region3.new(low, low + Vector3.new(4, 8, 4))
local channels = { "SolidMaterial", "SolidOccupancy", "LiquidOccupancy" }
terrain:WriteVoxelChannels(area, 4, {
  SolidMaterial = { { { Enum.Material.Sand }, { Enum.Material.Air } } },
  SolidOccupancy = { { { 0.5 }, { 0 } } },
  LiquidOccupancy = { { { 0.25 }, { 1 } } },
})
local data = terrain:ReadVoxelChannels(area, 4, channels)
assert(data.Size == Vector3.new(1, 2, 1))
assert(data.SolidMaterial[1][1][1] == Enum.Material.Sand)
assert(math.abs(data.SolidOccupancy[1][1][1] - 127 / 255) < 1e-6)
assert(math.abs(data.LiquidOccupancy[1][1][1] - 63 / 255) < 1e-6)
assert(data.SolidMaterial[1][2][1] == Enum.Material.Air and data.LiquidOccupancy[1][2][1] == 1)
assert(not pcall(function()
  terrain:WriteVoxelChannels(area, 4, { SolidOccupancy = { { { 1 }, { "bad" } } } })
end))
local m, o = terrain:ReadVoxels(area, 4)
assert(o[1][1][1] == 127 / 256 and m[1][2][1] == Enum.Material.Water)
terrain:WriteVoxelChannels(area, 4, { SolidOccupancy = { { { 1 }, { 0 } } } })
data = terrain:ReadVoxelChannels(area, 4, { "LiquidOccupancy" })
assert(data.SolidOccupancy == nil and data.LiquidOccupancy[1][1][1] == 0)
assert(data.LiquidOccupancy[1][2][1] == 1)
return true
