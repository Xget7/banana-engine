-- AnimationTracks are local to each Rook world. Play the same clip on the
-- authoritative character and its client copy, driven by the replicated state.
local players = game:GetService("Players")
local provider = game:GetService("KeyframeSequenceProvider")
local clips = {}
local bindings = {}
local function pose(parent, name, angle)
  local p = Instance.new("Pose")
  p.Name = name
  p.CFrame = angle or CFrame.identity
  p.Parent = parent
  return p
end
local function sample(state, u)
  local swing = math.sin(u * 2 * math.pi)
  local breath = 0.045 * swing
  -- Right/left shoulder, right/left hip, head, right/left elbow.
  if state == "Walk" or state == "Run" then
    local a = (state == "Run" and 0.92 or 0.56) * swing
    return -a, a, a, -a, -0.07, 0.38, 0.38
  elseif state == "Jump" then
    return 2.42, 2.42, 0.4, -0.38, 0.15, 0.35, 0.35
  elseif state == "Fall" then
    return 1.68 + breath, 1.68 - breath, -0.22, 0.24, -0.18, 0.1, 0.1
  elseif state == "Building" then
    return 1.07 + swing * 0.16, 0.32, -0.12, 0.12, -0.17 + breath, 0.16, 0.42
  elseif state == "Review" then
    return 0.07, 0.76 + 0.32 * swing, 0, 0, breath, 0, 0.5
  elseif state == "Inspecting" or state == "Architect" then
    return 0.89 + 0.19 * swing, 1.04, 0, 0, -0.26 + breath, 0.28, 0.12
  elseif state == "Paused" or state == "Blocked" then
    return 0.13, 0.22, 0, 0, -0.18, 0.38, 0.6
  end
  return breath, -breath, 0, 0, breath, 0, 0
end
local function clip(state, tall)
  local key = (tall and "R15" or "R6") .. state
  if clips[key] then
    return clips[key]
  end
  local seq = Instance.new("KeyframeSequence")
  seq.Loop = true
  seq.Priority = Enum.AnimationPriority.Movement
  local duration = ({ Walk = 0.84, Run = 0.58, Building = 1.05 })[state] or 2.4
  for i = 0, 4 do
    local k = Instance.new("Keyframe")
    k.Time = i * duration / 4
    local right, left, rLeg, lLeg, n, re, le = sample(state, i / 4)
    local root = pose(k, "HumanoidRootPart")
    local hips = tall and pose(root, "LowerTorso") or pose(root, "Torso")
    local chest = tall and pose(hips, "UpperTorso") or hips
    pose(chest, "Head", CFrame.Angles(tall and n or -n, 0, 0))
    for _, s in { -1, 1 } do
      local arm = s == 1 and right or left
      local leg = s == 1 and rLeg or lLeg
      local prefix = s == 1 and "Right" or "Left"
      if tall then
        local upper = pose(chest, prefix .. "UpperArm", CFrame.Angles(arm, 0, 0))
        pose(upper, prefix .. "LowerArm", CFrame.Angles(s == 1 and re or le, 0, 0))
        local thigh = pose(hips, prefix .. "UpperLeg", CFrame.Angles(leg, 0, 0))
        pose(thigh, prefix .. "LowerLeg", CFrame.Angles(math.min(0, leg) * 0.67, 0, 0))
      else
        pose(chest, prefix .. " Arm", CFrame.Angles(0, 0, arm * s))
        pose(hips, prefix .. " Leg", CFrame.Angles(0, 0, leg * s))
      end
    end
    seq:AddKeyframe(k)
  end
  clips[key] = provider:RegisterKeyframeSequence(seq)
  seq:Destroy()
  return clips[key]
end
local function track(b, state, id)
  if not b.tracks[id] then
    local a = Instance.new("Animation")
    a.Name = state
    a.AnimationId = id
    b.tracks[id] = b.animator:LoadAnimation(a)
    b.tracks[id].Looped = true
  end
  return b.tracks[id]
end
local function update(p)
  local model = p.Character
  if not model or not model.Parent then
    return
  end
  local b = bindings[p]
  if not b or b.model ~= model then
    local h = model:FindFirstChildOfClass("Humanoid")
    local animator = h and h:FindFirstChildOfClass("Animator")
    if not animator then
      return
    end
    b = {
      model = model,
      animator = animator,
      tall = model:FindFirstChild("UpperTorso") ~= nil,
      tracks = {},
    }
    local animate = model:FindFirstChild("Animate")
    b.ids = {}
    if animate then
      for _, name in { "Idle", "Walk", "Run", "Jump", "Fall" } do
        local group = animate:FindFirstChild(string.lower(name))
        local a = group and group:FindFirstChildOfClass("Animation")
        if a then
          b.ids[name] = a.AnimationId:match("%d+")
        end
      end
    end
    bindings[p] = b
  end
  local state = p:GetAttribute("CrewMotion") or "Idle"
  -- Optional per-player, rig-specific catalog overrides. Keep the local
  -- sequence running during asset delivery and if an asset is unavailable.
  local id = p:GetAttribute((b.tall and "R15" or "R6") .. state .. "Id") or b.ids[state]
  local nextTrack
  if id and tostring(id):match("^%d+$") then
    local remote = track(b, state, "rbxassetid://" .. id)
    if remote.Length > 0 then
      nextTrack = remote
    end
  end
  nextTrack = nextTrack or track(b, state, clip(state, b.tall))
  if b.current ~= nextTrack then
    if b.current then
      b.current:Stop(0.14)
    end
    nextTrack:Play(0.14)
    b.current = nextTrack
  end
end
local elapsed = 0
game:GetService("RunService").Heartbeat:Connect(function(dt)
  elapsed += dt
  if elapsed < 0.05 then
    return
  end
  elapsed = 0
  for _, p in players:GetPlayers() do
    if p:GetAttribute("CrewRole") then
      update(p)
    end
  end
end)
