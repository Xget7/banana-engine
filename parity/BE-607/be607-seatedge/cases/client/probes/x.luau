--! client
--! with server
local RunService = game:GetService("RunService")
local p = game.Players.LocalPlayer
local c = p.Character or p.CharacterAdded:Wait()
local h = c:WaitForChild("Humanoid")
local r = c:WaitForChild("HumanoidRootPart")
task.wait(2)
local floor = Instance.new("Part")
floor.Size = Vector3.new(200, 4, 200)
floor.CFrame = CFrame.new(300, 98, 300)
floor.Anchored = true
floor.Material = Enum.Material.Concrete
floor.Parent = workspace
local function frames(n) for _ = 1, n do RunService.Heartbeat:Wait() end end
local function run(tilt, rise)
	local s = Instance.new("Seat")
	s.Size = Vector3.new(4, 1, 4)
	s.CFrame = CFrame.new(300, 100 + rise, 300) * CFrame.Angles(math.rad(tilt), 0, 0)
	s.Anchored = true
	s.Parent = workspace
	c:PivotTo(s.CFrame * CFrame.new(0, 2, 0))
	local w = Instance.new("Weld")
	w.Part0 = s
	w.Part1 = r
	w.C0 = CFrame.new(0, 0.5, 0)
	w.C1 = CFrame.new(0, -1.5, 0)
	w.Parent = s
	h.Sit = true
	frames(2)
	s.Anchored = false
	frames(130)
	log("BE-607 seatedge", tilt, rise, string.format("%.2f %.0f", s.Position.Y - 100, math.deg(math.acos(math.clamp(s.CFrame.UpVector.Y, -1, 1)))), h:GetState().Name)
	w:Destroy() s:Destroy() h.Sit = false
	frames(10)
end
for _, rise in { 11, 11.5, 11.9, 12, 12.1, 12.5, 13 } do run(20, rise) end for _, tilt in { 15, 18, 22, 25 } do run(tilt, 12) end
log("done")
