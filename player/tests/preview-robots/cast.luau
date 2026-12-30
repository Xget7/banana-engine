local robots = game:GetService("ServerStorage"):WaitForChild("CityRobots")
local rows = {
  { "interviewer", "designer", "planner", "models", "gameplay", "ui" },
  { "map", "vfx", "sfx", "animation", "testing", "supervisor" },
}
for row, roles in rows do
  for i, role in roles do
    local x = state == "portraits" and (row * 10 + i) * 60 or ((#roles + 1) / 2 - i) * 4.6
    robots:Fire(
      "place",
      role,
      state == "portraits" and "ready" or state,
      x,
      row == 1 and 3.6 or 0,
      row == 1 and 0 or -6
    )
  end
end
local riser = Instance.new("Part")
riser.Anchored = true
riser.Size = Vector3.new(30, 3.6, 5)
riser.Position = Vector3.new(0, 1.8, 0.4)
riser.Color = Color3.fromRGB(58, 78, 112)
riser.Material = Enum.Material.SmoothPlastic
riser.Parent = workspace
