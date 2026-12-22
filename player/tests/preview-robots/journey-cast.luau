local commands = game:GetService("ServerStorage"):WaitForChild("CityRobots")
local script = {
  hello = { { 0, "greet" }, { 6, "home" } },
  review = { { 0, "work" }, { 3, "review" } },
  passed = { { 0, "work" }, { 11, "leave" } },
  home = { { 0, "work" }, { 11, "leave" } },
  stuck = { { 0, "work" }, { 4, "work", 2 }, { 8, "asks", 2 }, { 11, "leave" } },
}
for _, beat in script[ending] do
  task.delay(1 + beat[1], function()
    for _, role in roles do
      if beat[2] == "home" then
        commands:Fire("leave", role, "home")
      elseif beat[2] == "leave" then
        commands:Fire("leave", role, ending)
      else
        commands:Fire("step", role, beat[2], beat[3] or 1)
      end
    end
  end)
end
