--! player
local Players = game:GetService("Players")
local owned = {}
local function make(class, parent, props)
  local o = Instance.new(class)
  owned[#owned + 1] = o
  for k, v in props do
    o[k] = v
  end
  o.Parent = parent
  return o
end
local water = CFrame.new(200, 306, 60)
local ok, err = pcall(function()
  make("Part", workspace, { Anchored = true, Size = Vector3.new(60, 1, 60), Position = Vector3.new(200, 300, 0) })
  make("Seat", workspace, { Anchored = true, Position = Vector3.new(215, 301, -15) })
  make("TrussPart", workspace, { Anchored = true, Size = Vector3.new(2, 20, 2), Position = Vector3.new(185, 310.5, 0) })
  workspace.Terrain:FillBlock(water, Vector3.new(24, 12, 24), Enum.Material.Water)
  local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
  local character = player.Character or player.CharacterAdded:Wait()
  character:WaitForChild("HumanoidRootPart", 10)
  character:PivotTo(CFrame.new(200, 304, 25))
  local rig = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
  owned[#owned + 1] = rig
  rig.Name = "Npc103"
  rig:PivotTo(CFrame.new(200, 304, 0))
  rig.Parent = workspace
  local humanoid, root = rig.Humanoid, rig.HumanoidRootPart
  root:SetNetworkOwner(nil)
  local seen = {}
  humanoid.StateChanged:Connect(function(old, new)
    seen[#seen + 1] = `{old.Name}>{new.Name}/{humanoid:GetState().Name}`
  end)
  local function say(name, seconds)
    task.wait(seconds or 1.2)
    log(`BE-599 {name} server state {humanoid:GetState().Name} seen {table.concat(seen, " ")}`)
    table.clear(seen)
    workspace:SetAttribute("Npc103", name)
    task.wait(0.4)
  end
  say("stand", 2)
  humanoid:MoveTo(Vector3.new(206, 303, 0))
  say("walk")
  humanoid:ChangeState(Enum.HumanoidStateType.Jumping)
  say("jump", 1.5)
  rig:PivotTo(CFrame.new(200, 330, 0))
  say("falling", 0.2)
  say("landed")
  humanoid.Sit = true
  say("sit")
  humanoid:ChangeState(Enum.HumanoidStateType.Jumping)
  say("stood", 1.5)
  rig:PivotTo(CFrame.new(215, 304, -15))
  say("seat")
  humanoid.Jump = true
  say("unseat", 1.5)
  humanoid.PlatformStand = true
  say("platform")
  humanoid.PlatformStand = false
  say("platform off")
  humanoid:ChangeState(Enum.HumanoidStateType.Physics)
  say("physics")
  humanoid:ChangeState(Enum.HumanoidStateType.GettingUp)
  say("up", 1.5)
  humanoid:ChangeState(Enum.HumanoidStateType.Ragdoll)
  say("ragdoll", 2)
  rig:PivotTo(CFrame.new(200, 308, 60))
  say("swim", 1.5)
  rig:PivotTo(CFrame.new(186.6, 304, 0) * CFrame.Angles(0, math.pi / 2, 0))
  task.wait(0.5)
  humanoid:MoveTo(Vector3.new(180, 320, 0))
  say("climb", 1)
  rig:PivotTo(CFrame.new(200, 304, 0))
  say("off truss", 1.5)
  humanoid.Health = 50
  say("hurt")
  humanoid.Health = 0
  say("dead")
  workspace:SetAttribute("Npc103", "done")
  task.wait(1)
  workspace:SetAttribute("Npc103", nil)
end)
workspace.Terrain:FillBlock(water, Vector3.new(24, 12, 24), Enum.Material.Air)
for i = #owned, 1, -1 do
  pcall(owned[i].Destroy, owned[i])
end
if not ok then
  log("ABORT", tostring(err))
end
log("done")
