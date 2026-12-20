local p = Instance.new("Part")
p.Anchored = true
p.Size = Vector3.new(2, 2, 2)
p.Parent = workspace
local a = Instance.new("Attachment", p)
a:SetAxis(Vector3.zAxis)
a:SetSecondaryAxis(Vector3.new(1, 1, 0))
assert(math.abs(a:GetAxis():Dot(a:GetSecondaryAxis())) < 1e-5)
local q = p:Clone()
q.Parent = workspace
local hinge = Instance.new("HingeConstraint")
hinge.Attachment0 = a
local hingeOther = q:FindFirstChildOfClass("Attachment")
hinge.Attachment1 = hingeOther
hinge.Parent = workspace
local snapshot = a:GetConstraints()
assert(snapshot[1] == hinge)
hinge:Destroy()
assert(#a:GetConstraints() == 0 and #hingeOther:GetConstraints() == 0, "destroyed constraint")
assert(#snapshot == 1 and snapshot[1] == hinge, "mutated snapshot")
local sensor = Instance.new("FluidForceSensor", p)
local function drag(v)
  local f = sensor:EvaluateAsync(Vector3.xAxis * v, Vector3.zero, CFrame.new())
  return f.X
end
assert(drag(5) < 0 and math.abs(drag(10) / drag(5) - 4) < 0.001)
p:Destroy()
q:Destroy()
return true
