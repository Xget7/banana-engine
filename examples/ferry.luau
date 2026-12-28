local ferry = workspace.Ferry.PrimaryPart
local start = ferry.Position
task.wait(0.5)
assert((ferry.Position - start).Magnitude > 2, "Ferry did not move")
return true
