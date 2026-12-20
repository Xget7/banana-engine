assert(workspace:FindFirstChild("Target"), "missing target")
local unknown = assert(workspace:FindFirstChild("Unknown"), "missing unknown instance")
assert(unknown.ClassName == "FutureGadget", "future class")
return true
