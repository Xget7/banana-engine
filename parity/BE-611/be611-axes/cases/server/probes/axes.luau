local RunService = game:GetService("RunService")
local made, kinds = {}, {}
local function rig(name, block, floor, angle, speed, push)
  local i = #kinds
  local at = Vector3.new((i % 8) * 200, 500, math.floor(i / 8) * 200)
  local f = Instance.new("Part")
  f.Size, f.CFrame, f.Anchored = Vector3.new(160, 1, 160), CFrame.new(at) * CFrame.Angles(0, math.rad(floor), 0), true
  f.Parent = workspace
  local p = Instance.new("Part")
  p.Size, p.CFrame = Vector3.new(4, 1, 4), CFrame.new(at + Vector3.new(0, 1, 0)) * CFrame.Angles(0, math.rad(block), 0)
  p.Parent = workspace
  local a = Instance.new("Attachment")
  a.Parent = p
  local v = Instance.new("VectorForce")
  v.Attachment0, v.RelativeTo, v.ApplyAtCenterOfMass, v.Force = a, Enum.ActuatorRelativeTo.World, true, Vector3.zero
  v.Parent = p
  made[#made + 1], made[#made + 2] = f, p
  kinds[#kinds + 1] = { name = name, p = p, force = v, w = p.Mass * workspace.Gravity, angle = angle, speed = speed, push = push, x = {}, z = {} }
end
for _, turn in { { 0, 0 }, { 30, 0 }, { 45, 0 }, { 0, 45 }, { 45, 45 } } do
  for _, angle in { 0, 20, 45, 70 } do
    rig("block " .. turn[1] .. " floor " .. turn[2] .. " angle " .. angle, turn[1], turn[2], angle)
  end
end
for _, speed in { 0.5, 1, 3, 10, 40 } do
  for _, push in { 0.1, 0.2, 0.28 } do
    rig("speed " .. speed .. " push " .. push, 0, 0, nil, speed, push)
  end
end
rig("speed 40 block 30 push 0.2", 30, 0, nil, 40, 0.2)
rig("speed 10 block 45 push 0.2", 45, 0, nil, 10, 0.2)
task.wait(2)
for _, k in kinds do
  if k.speed then
    k.p.AssemblyLinearVelocity = Vector3.new(k.speed, 0, 0)
    k.force.Force = Vector3.new(0, 0, k.push * k.w)
  end
end
local t = 0
for step = 0, 40 do
  local f = 0.2 + step * 0.00625
  for _, k in kinds do
    if k.angle and not k.done then
      local a = math.rad(k.angle)
      k.dir = Vector3.new(math.cos(a), 0, math.sin(a))
      k.force.Force = k.dir * k.w * f
    end
  end
  for n = 1, 6 do
    RunService.Heartbeat:Wait()
    t += 1
    for _, k in kinds do
      if k.speed and t <= 24 then
        local v = k.p.AssemblyLinearVelocity
        table.insert(k.x, string.format("%.2f", v.X))
        table.insert(k.z, string.format("%.2f", v.Z))
      end
    end
  end
  for _, k in kinds do
    if k.angle and not k.done then
      local v = k.p.AssemblyLinearVelocity
      if v.Magnitude > 0.6 then
        k.done = string.format("%.4f heading %.0f", f, math.deg(math.atan2(v.Z, v.X)))
        k.force.Force = Vector3.zero
      end
    end
  end
end
for _, k in kinds do
  if k.speed then
    log("BE-611 axes", k.name, "x", table.concat(k.x, " "))
    log("BE-611 axes", k.name, "z", table.concat(k.z, " "))
  else
    log("BE-611 axes", k.name, "breaks", k.done or "none")
  end
end
for _, o in made do o:Destroy() end
log("done")
