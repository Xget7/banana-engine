local brick = assert(workspace:FindFirstChild("Brick"), "missing Brick")
assert(brick.Anchored and brick.Material == Enum.Material.Wood, "part properties")
assert(workspace.Backward.Value == brick, "backward reference")
if game:GetService("RunService"):IsServer() then
  assert(workspace.Forward.Value == workspace.ForwardTarget, "forward reference")
else
  assert(workspace:FindFirstChild("ForwardTarget") == nil, "camera replicated")
  assert(workspace.Forward.Value == nil, "client camera reference")
end
assert(brick:GetAttribute("Greeting") == "hello ☺", "Unicode attribute")
assert(brick:GetAttribute("Binary") == string.char(0, 1, 2, 255), "binary attribute")
assert(brick:HasTag("Alpha") and brick:HasTag("Beta"), "tags")
assert(workspace.Text.Value == "Hello <&> ]]> \r\n line\tend☺😀", "line endings")
assert(workspace.Kit.Caption.Size == UDim2.new(0.5, 10, 0.25, -5), "UI size")
local materials, occupancy =
  workspace.Terrain:ReadVoxels(Region3.new(Vector3.zero, Vector3.one * 4), 4)
assert(materials[1][1][1] == Enum.Material.Grass and occupancy[1][1][1] > 0.99, "terrain")
return true
