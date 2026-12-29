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
local function swing(class, length)
	local at = V((#cases - 14) * 20, 240, 900)
	local base = Instance.new("Part")
	base.Anchored, base.CanCollide, base.Size, base.Position = true, false, V(0.5, 0.5, 0.5), at
	base.Parent = folder
	local part = Instance.new("Part")
	part.CanCollide, part.Size, part.Position = false, V(1, 1, 1), at + V(length, 0, 0)
	local a, b = Instance.new("Attachment"), Instance.new("Attachment")
	a.Parent, b.Parent = base, part
	local joint = Instance.new(class .. "Constraint")
	joint.Attachment0, joint.Attachment1 = a, b
	if class == "Hinge" then
		a.CFrame = CFrame.Angles(0, math.pi / 2, 0)
		b.CFrame = CFrame.new(-length, 0, 0) * a.CFrame
	else
		joint.Length = length
	end
	joint.Parent = part
	part.Parent = folder
	table.insert(cases, { label = class, part = part, ratio = length, at = at, arm = V(length, 0, 0) })
end
for _, length in { 1, 1.8, 2, 4 } do
	swing("Hinge", length)
end
swing("Rod", 1)
swing("Rod", 3)
swing("Rope", 3)
local function near(angle)
	return math.floor(angle / 2 + 0.5) * 2
end
local start = workspace.DistributedGameTime
while workspace.DistributedGameTime - start < 6 do
	game:GetService("RunService").PostSimulation:Wait()
	for _, case in cases do
		local right = if case.at then (case.part.Position - case.at).Unit else case.part.CFrame.RightVector
		local angle = math.deg(math.acos(math.clamp(right.X, -1, 1)))
		if #case < 3 and case.last and math.abs(angle - case.last) > 0.05 then
			local rising = angle > case.last
			if case.rising ~= nil and rising ~= case.rising then
				table.insert(case, case.last)
			end
			case.rising = rising
		end
		case.last = angle
	end
end
for _, case in cases do
	for turn, angle in ipairs(case) do
		log("BE-631", case.at and "swing" or "friction", case.label, case.ratio, "turn", turn, near(angle))
	end
	if case.ratio > 0 and not case.at then
		log("BE-631", "friction", case.label, case.ratio, "rest", near(case.last))
	end
end
folder:Destroy()
log("done")
