-- Compare queries on an incomplete, detached rig without loading avatar assets.
local function sample(label, fn)
  local ok, result = pcall(fn)
  log(label, ok, if ok then result else "error")
end
local root = Instance.new("Folder")
local ok, problem = pcall(function()
  local function make(kind, names)
    local rig = Instance.new("Model", root)
    local h = Instance.new("Humanoid", rig)
    h.RigType = kind
    for _, name in names do
      Instance.new("Part", rig).Name = name
    end
    return h, rig
  end
  local classic, a =
    make(Enum.HumanoidRigType.R6, { "Torso", "Left Leg", "Head", "HumanoidRootPart" })
  local modern, b = make(
    Enum.HumanoidRigType.R15,
    { "UpperTorso", "LeftFoot", "RightHand", "Head", "HumanoidRootPart" }
  )
  sample("R6 leg", function()
    return classic:GetLimb(a["Left Leg"])
  end)
  sample("R15 foot", function()
    return modern:GetLimb(b.LeftFoot)
  end)
  sample("R15 hand", function()
    return modern:GetBodyPartR15(b.RightHand)
  end)
  sample("R6 body", function()
    return classic:GetBodyPartR15(a.Head)
  end)
  sample("foreign", function()
    return modern:GetLimb(a.Head)
  end)
  local foot = b.LeftFoot
  foot:Destroy()
  sample("destroyed", function()
    return modern:GetLimb(foot)
  end)
  classic.WalkSpeed = 12
  classic:Move(Vector3.new(0, 0, -1))
  sample("movement", function()
    return classic:GetMoveVelocity()
  end)
  sample("stationary", function()
    return modern:GetMoveVelocity()
  end)
end)
root:Destroy()
if not ok then
  error(problem)
end
