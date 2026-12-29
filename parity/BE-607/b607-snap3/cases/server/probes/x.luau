local RunService = game:GetService("RunService")
local V = Vector3.new
local owned, rigs = {}, {}
local function make(class, parent, props)
  local o = Instance.new(class)
  for k, v in props or {} do o[k] = v end
  o.Parent = parent
  table.insert(owned, o)
  return o
end
local function n(x) return (string.gsub(string.format("%.3f", x), "^%-0%.000$", "0.000")) end
local plain = PhysicalProperties.new(1, 0, 0, 0, 0)
local function rig(label, class, who, by, frames, weight)
  local at = V(-100, 60, -1000) + V((#rigs % 6) * 50, 0, math.floor(#rigs / 6) * -40)
  local hold = make("Part", workspace, { Size = V(1, 1, 1), Anchored = true, CanCollide = false, CFrame = CFrame.new(at + V(0, 12, 0)) })
  local part = make("Part", workspace, { Size = V(2, 2, 2), Anchored = true, CanCollide = false, CustomPhysicalProperties = plain, CFrame = CFrame.new(at) })
  local a0, a1 = make("Attachment", hold), make("Attachment", part)
  a0.WorldCFrame = CFrame.new(at + V(0, 4, 0))
  a1.WorldCFrame = CFrame.new(at + V(0, 4, 0))
  make(class, part, { Attachment0 = a0, Attachment1 = a1 })
  if not weight then
    local centre = make("Attachment", part)
    make("VectorForce", part, { Attachment0 = centre, RelativeTo = Enum.ActuatorRelativeTo.World, ApplyAtCenterOfMass = true, Force = V(0, part.Mass * workspace.Gravity, 0) })
  end
  table.insert(rigs, { label = label, part = part, move = who == "holder" and hold or part, at = at, by = by, frames = frames, rows = {} })
end
rig("holder 0.05", "BallSocketConstraint", "holder", V(0.05, 0, 0), 1)
rig("holder 1", "BallSocketConstraint", "holder", V(1, 0, 0), 1)
rig("holder 1 hinge", "HingeConstraint", "holder", V(1, 0, 0), 1)
rig("holder 1 slider", "PrismaticConstraint", "holder", V(0, 1, 0), 1)
rig("holder 0.05 x20", "BallSocketConstraint", "holder", V(0.05, 0, 0), 20)
rig("holder 0.2 x20", "BallSocketConstraint", "holder", V(0.2, 0, 0), 20)
rig("holder 0.2 x20 slider", "PrismaticConstraint", "holder", V(0, 0.2, 0), 20)
rig("holder 0.2 x20 hinge", "HingeConstraint", "holder", V(0.2, 0, 0), 20)
rig("holder 0.2 x20 weight", "BallSocketConstraint", "holder", V(0.2, 0, 0), 20, true)
rig("part 0.05 x20", "BallSocketConstraint", "part", V(0.05, 0, 0), 20)
rig("part 0.2 x20", "BallSocketConstraint", "part", V(0.2, 0, 0), 20)
for _ = 1, 3 do RunService.Heartbeat:Wait() end
for _, r in rigs do r.part.Anchored = false; r.part:SetNetworkOwner(nil) end
for _ = 1, 8 do RunService.Heartbeat:Wait() end
for f = 1, 60 do
  for _, r in rigs do
    if f <= r.frames then r.move.CFrame += r.by end
  end
  RunService.Heartbeat:Wait()
  if f == 1 or f == 2 or f == 4 or f == 20 or f == 21 or f == 40 or f == 60 then
    for _, r in rigs do
      local d = r.part.Position - r.at
      local _, angle = r.part.CFrame:ToAxisAngle()
      table.insert(r.rows, string.format("%d: %s %s %s a %s v %s w %s", f, n(d.X), n(d.Y), n(d.Z), n(math.deg(angle)), n(r.part.AssemblyLinearVelocity.Magnitude), n(r.part.AssemblyAngularVelocity.Magnitude)))
    end
  end
end
for _, r in rigs do
  for _, row in r.rows do log("SNAP", r.label, "|", row) end
end
for i = #owned, 1, -1 do pcall(owned[i].Destroy, owned[i]) end
log("done")
