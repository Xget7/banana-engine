--! player
local Players = game:GetService("Players")
local made = {}
local function make(class, props)
	local o = Instance.new(class)
	made[#made + 1] = o
	for k, v in props do
		o[k] = v
	end
	o.Parent = workspace
	return o
end
make("Part", { Anchored = true, Size = Vector3.new(80, 1, 80), Position = Vector3.new(200, 300, 0) })
make("Seat", { Anchored = true, Position = Vector3.new(215, 301, -15) })
local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
local character = player.Character or player.CharacterAdded:Wait()
character:WaitForChild("HumanoidRootPart", 10)
task.wait(1)
character:PivotTo(CFrame.new(200, 304, 15))
task.wait(4)
local function rigged(at)
	local rig = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	made[#made + 1] = rig
	rig:PivotTo(CFrame.new(at))
	rig.Parent = workspace
	return rig, rig.Humanoid, rig.HumanoidRootPart
end
local function owner(part)
	local ok, v = pcall(part.GetNetworkOwner, part)
	if not ok then
		return "error"
	end
	return (v and "player" or "server") .. (part:GetNetworkOwnershipAuto() and "" or " manual")
end
for _, set in { "nil", "auto" } do
	local rig, humanoid, root = rigged(Vector3.new(200, 304, 0))
	if set == "nil" then
		root:SetNetworkOwner(nil)
	end
	local seen = {}
	humanoid.StateChanged:Connect(function(_, new)
		seen[#seen + 1] = new.Name
	end)
	local function say(name, seconds)
		task.wait(seconds or 1.2)
		log("BE-633 npc", set, name, "owner", owner(root), "state", humanoid:GetState().Name, "seen", table.concat(seen, " "))
		table.clear(seen)
	end
	say("stand", 2)
	humanoid:MoveTo(Vector3.new(208, 303, 0))
	say("walk")
	log("BE-633 npc", set, "walked", math.round(root.Position.X - 200))
	humanoid.Jump = true
	say("jump", 1.5)
	rig:PivotTo(CFrame.new(215, 304, -15))
	say("seat")
	humanoid.Jump = true
	say("unseat", 1.5)
	say("later")
	rig:Destroy()
end
for i = #made, 1, -1 do
	pcall(made[i].Destroy, made[i])
end
log("done")
