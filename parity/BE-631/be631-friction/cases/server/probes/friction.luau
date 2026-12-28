local V = Vector3.new
local folder = Instance.new("Folder")
folder.Parent = workspace
local G = workspace.Gravity
local cases = {}
local function add(label, size, arm, ratio)
	local index = #cases
	local at = V(index * 12, 200, 900)
	local base = Instance.new("Part")
	base.Anchored, base.CanCollide, base.Size, base.Position = true, false, V(0.5, 0.5, 0.5), at
	base.Parent = folder
	local part = Instance.new("Part")
	part.CanCollide, part.Size, part.Position = false, size, at + arm
	local a, b = Instance.new("Attachment"), Instance.new("Attachment")
	b.Position = -arm
	a.Parent, b.Parent = base, part
	local socket = Instance.new("BallSocketConstraint")
	socket.Attachment0, socket.Attachment1 = a, b
	socket.MaxFrictionTorque = ratio * part.Mass * G * arm.X
	socket.Parent = part
	part.Parent = folder
	table.insert(cases, { label = label, part = part, arm = arm, ratio = ratio })
end
for _, ratio in { 0, 0.25, 0.4, 0.6, 0.8, 0.95, 1.05, 1.5 } do
	add("cube", V(1, 1, 1), V(1, 0, 0), ratio)
end
for _, ratio in { 0.4, 0.8, 1.2 } do
	add("long", V(3, 0.5, 0.5), V(2, -0.5, 0), ratio)
	add("near", V(1, 2, 1), V(0.3, -1, 0), ratio)
end
local waited = 0
for _, at in { 0.1, 0.5, 2, 6 } do
	task.wait(at - waited)
	waited = at
	for _, case in cases do
		local angle = math.deg(math.acos(math.clamp(case.part.CFrame.RightVector.X, -1, 1)))
		log("BE-631", "friction", case.label, case.ratio, at, math.floor(angle / 2 + 0.5) * 2)
	end
end
folder:Destroy()
log("done")
