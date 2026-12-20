local function rig(kind, names)
  local model = Instance.new("Model")
  local humanoid = Instance.new("Humanoid")
  humanoid.RigType = kind
  humanoid.Parent = model
  for _, name in names do
    local part = Instance.new("Part")
    part.Name = name
    part.Anchored = true
    part.Parent = model
  end
  model.Parent = workspace
  return model, humanoid
end

local classic, r6 =
  rig(Enum.HumanoidRigType.R6, { "HumanoidRootPart", "Torso", "Head", "Left Leg" })
local modern, r15 = rig(
  Enum.HumanoidRigType.R15,
  { "HumanoidRootPart", "UpperTorso", "LowerTorso", "Head", "LeftFoot", "RightHand" }
)
assert(r6:GetLimb(classic["Left Leg"]) == Enum.Limb.LeftLeg)
assert(r15:GetLimb(modern.LeftFoot) == Enum.Limb.LeftLeg)
assert(r15:GetLimb(modern.RightHand) == Enum.Limb.RightArm)
assert(r15:GetBodyPartR15(modern.LeftFoot) == Enum.BodyPartR15.LeftFoot)
assert(not pcall(function()
  r15:GetLimb(classic["Left Leg"])
end))
assert(r6:GetMoveVelocity() == Vector3.zero)
r6.WalkSpeed = 12
r6:Move(Vector3.new(0, 0, -1))
assert((r6:GetMoveVelocity() - Vector3.new(0, 0, -12)).Magnitude < 0.001)
assert(r15:GetMoveVelocity() == Vector3.zero)
r6:Move(Vector3.zero)
assert(r6:GetMoveVelocity() == Vector3.zero)
classic:Destroy()
modern:Destroy()
return true
