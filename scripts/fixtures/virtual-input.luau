local input = game:GetService("UserInputService")
if game:GetService("RunService"):IsServer() then
  local virtual = input:CreateVirtualInput()
  assert(typeof(virtual) == "Object" and virtual:IsA("VirtualInput"))
  return true
end
local actions = game:GetService("ContextActionService")
local virtual = input:CreateVirtualInput()
local states = {}
actions:BindAction("ProbeAction", function(_, state)
  table.insert(states, state.Name)
end, false, Enum.KeyCode.Q)
virtual:SendKey(true, Enum.KeyCode.Q)
task.wait(0.05)
assert(input:IsKeyDown(Enum.KeyCode.Q), "key not held")
actions:UnbindAction("ProbeAction")
virtual:SendKey(false, Enum.KeyCode.Q)
task.wait(0.05)
assert(not input:IsKeyDown(Enum.KeyCode.Q), "stuck key")
assert(table.concat(states, ",") == "Begin,Cancel", table.concat(states, ","))
return true
