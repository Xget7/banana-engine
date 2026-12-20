local ps = game:GetService("Players")
local p = ps:GetPlayers()[1]
assert(p)
local removals = 0
ps.PlayerRemoving:Connect(function(who, why)
  assert(who == p and why == Enum.PlayerExitReason.CreatorKick)
  removals += 1
end)
task.wait(0.2)
p:Kick("test")
task.wait(0.3)
assert(removals == 1 and #ps:GetPlayers() == 0, "disconnect did not complete")
return true
