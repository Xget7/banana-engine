--! client
--! with server
local RunService = game:GetService("RunService")
local frame = 0
RunService.PreAnimation:Connect(function()
  frame += 1
end)
local rig = workspace:WaitForChild("Npc103", 20)
local humanoid = rig and rig:WaitForChild("Humanoid", 10)
if not humanoid then
  log("ABORT no rig")
else
  local seen, deadline, last = {}, os.clock() + 45, nil
  humanoid.StateChanged:Connect(function(old, new)
    seen[#seen + 1] = `{old.Name}>{new.Name}/{humanoid:GetState().Name}`
  end)
  for _, name in { "Jumping", "Seated", "Swimming", "Climbing", "FreeFalling" } do
    humanoid[name]:Connect(function(value)
      seen[#seen + 1] = `{name}={tostring(value == true or value == false and value or math.floor((value or 0) + 0.5))}`
    end)
  end
  humanoid.Died:Connect(function()
    seen[#seen + 1] = "Died"
  end)
  while os.clock() < deadline do
    local now = workspace:GetAttribute("Npc103")
    if now ~= last then
      last = now
      if now == "done" then
        break
      end
      if now then
        log(`BE-599 {now} client state {humanoid.Parent and humanoid:GetState().Name} seen {table.concat(seen, " ")}`)
        table.clear(seen)
      end
    end
    task.wait()
  end
end
log("done")
