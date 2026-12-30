local commands = game:GetService("ServerStorage"):WaitForChild("CityRobots")
for i, place in { { 22, -20 }, { -24, -14 }, { 6, -34 }, { -10, 18 }, { 30, 14 }, { -34, 22 } } do
  local house = Instance.new("Part")
  house.Name = "House"
  house.Anchored = true
  house.Size = Vector3.new(6 + i % 3 * 2, 5 + i % 2 * 4, 7)
  house.CFrame = CFrame.new(place[1], house.Size.Y / 2, place[2] - 40)
  house.Color = Color3.fromHSV(i / 7, 0.35, 0.85)
  house.Parent = workspace
end
local script = {
  upnext = { { 0, "queue" } },
  roam = { { 0, "work" } },
  close = { { 0, "work" } },
  playtest = { { 0, "playtesting" } },
  hello = { { 0, "greet" }, { 6, "home" } },
  review = { { 0, "work" }, { 3, "review" } },
  passed = { { 0, "work" }, { 11, "leave" } },
  home = { { 0, "work" }, { 11, "leave" } },
  stuck = { { 0, "work" }, { 4, "work", 2 }, { 8, "asks", 2 }, { 11, "leave" } },
}
if ending == "handoff" then
  task.delay(1, function()
    commands:Fire("step", roles[1], "work", 1)
    task.wait(3)
    commands:Fire("step", roles[2], "work", 1)
    commands:Fire("leave", roles[1], "handoff", roles[2])
  end)
end
for _, beat in script[ending] or {} do
  task.delay(1 + beat[1], function()
    for _, role in roles do
      if beat[2] == "home" then
        commands:Fire("leave", role, "home")
      elseif beat[2] == "leave" then
        commands:Fire("leave", role, ending)
      else
        commands:Fire("step", role, beat[2], beat[3] or 1)
        if ending == "playtest" then
          commands:Fire("post", role, -6, 0, -36, 10, 8)
        end
      end
    end
  end)
end
