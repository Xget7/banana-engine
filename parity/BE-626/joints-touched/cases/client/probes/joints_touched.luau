--! client
local side = if game:GetService("RunService"):IsServer() then "server" else "client"
local baseX = if side == "server" then 0 else 600

local function part(parent, name, size, position, anchored)
    local p = Instance.new("Part")
    p.Name = name
    p.Size = size
    p.CFrame = CFrame.new(position)
    p.Anchored = anchored or false
    p.Parent = parent
    return p
end
local function joint(part0, part1)
    local j = Instance.new("Motor6D")
    j.Name = part1.Name
    j.Part0, j.Part1 = part0, part1
    j.C0 = part0.CFrame:ToObjectSpace(part1.CFrame)
    j.Parent = part0
    return j
end

local function rig(kind, x, hip)
    local origin = Vector3.new(x, 800, 0)
    local floor = part(workspace, "Floor", Vector3.new(60, 1, 20), origin + Vector3.new(0, -0.5, 0), true)
    local model = Instance.new("Model")
    model.Name = "Rig"
    local height = if kind == "R6" then 3 else 3
    local root = part(model, "HumanoidRootPart", Vector3.new(2, 2, 1), origin + Vector3.new(0, height, 0))
    root.Transparency = 1
    local function limb(name, size, dx, dy, from)
        local p = part(model, name, size, root.Position + Vector3.new(dx, dy, 0))
        joint(from or root, p)
        return p
    end
    if kind == "R6" then
        local torso = limb("Torso", Vector3.new(2, 2, 1), 0, 0)
        limb("Head", Vector3.new(2, 1, 1), 0, 1.5, torso)
        limb("Left Arm", Vector3.new(1, 2, 1), -1.5, 0, torso)
        limb("Right Arm", Vector3.new(1, 2, 1), 1.5, 0, torso)
        limb("Left Leg", Vector3.new(1, 2, 1), -0.5, -2, torso)
        limb("Right Leg", Vector3.new(1, 2, 1), 0.5, -2, torso)
    else
        local lower = limb("LowerTorso", Vector3.new(2, 0.4, 1), 0, -0.8)
        local upper = limb("UpperTorso", Vector3.new(2, 1.6, 1), 0, 0.2, lower)
        limb("Head", Vector3.new(1.2, 1.2, 1.2), 0, 1.6, upper)
        for _, s in { { "Left", -1 }, { "Right", 1 } } do
            local a = limb(s[1] .. "UpperArm", Vector3.new(1, 1.2, 1), 1.5 * s[2], 0.4, upper)
            local b = limb(s[1] .. "LowerArm", Vector3.new(1, 1.1, 1), 1.5 * s[2], -0.6, a)
            limb(s[1] .. "Hand", Vector3.new(1, 0.3, 1), 1.5 * s[2], -1.3, b)
            local c = limb(s[1] .. "UpperLeg", Vector3.new(1, 1.2, 1), 0.5 * s[2], -1.5, lower)
            local e = limb(s[1] .. "LowerLeg", Vector3.new(1, 1.2, 1), 0.5 * s[2], -2.4, c)
            limb(s[1] .. "Foot", Vector3.new(1, 0.3, 1), 0.5 * s[2], -2.85, e)
        end
    end
    local humanoid = Instance.new("Humanoid")
    humanoid.RigType = Enum.HumanoidRigType[kind]
    if hip then humanoid.HipHeight = hip end
    humanoid.RequiresNeck = false
    humanoid.BreakJointsOnDeath = false
    model.PrimaryPart = root
    humanoid.Parent = model
    model.Parent = workspace
    return { model = model, floor = floor, root = root, humanoid = humanoid, origin = origin }
end

local function frames(n) for _ = 1, n do task.wait() end end

local function watch(r)
    local w = { events = {}, counts = {}, connections = {} }
    local function add(key)
        w.counts[key] = (w.counts[key] or 0) + 1
        if #w.events < 14 then table.insert(w.events, key) end
    end
    local function hook(signal, make)
        table.insert(w.connections, signal:Connect(function(a, b) add(make(a, b)) end))
    end
    hook(r.humanoid.Touched, function(other, limb) return "H(" .. other.Name .. "," .. (limb and limb.Name or "nil") .. ")" end)
    function w.parts(list)
        for _, p in list do
            hook(p.Touched, function(other) return p.Name .. "(" .. other.Name .. ")" end)
            hook(p.TouchEnded, function(other) return p.Name .. " end(" .. other.Name .. ")" end)
        end
    end
    function w.report(step, filter)
        local keys = {}
        for key, n in w.counts do
            if not filter or string.find(key, filter) then table.insert(keys, key .. "=" .. (if n > 5 then "many" else n)) end
        end
        table.sort(keys)
        for i = 1, math.max(#keys, 1), 6 do
            log(step, "counts", table.concat(keys, " ", i, math.min(i + 5, #keys)))
        end
    end
    function w.order(step)
        log(step, "order", table.concat(w.events, " "))
    end
    function w.clear()
        table.clear(w.events)
        table.clear(w.counts)
    end
    function w.close()
        for _, c in w.connections do c:Disconnect() end
    end
    return w
end

local function done(r, w)
    w.close()
    r.model:Destroy()
    r.floor:Destroy()
    frames(3)
end

local function sensor(name, position, size)
    local s = part(workspace, name, size or Vector3.new(0.6, 0.6, 3), position, true)
    s.CanCollide = false
    return s
end

local x = baseX
for _, kind in { "R6", "R15" } do
    for _, hip in { 0, 2 } do
        x += 80
        local label = "BE-402 " .. side .. " " .. kind .. " hip" .. hip
        local r = rig(kind, x, hip)
        local w = watch(r)
        frames(120)
        w.report(label .. " settle H", "^H")
        w.clear()
        frames(120)
        w.report(label .. " still H", "^H")
        w.clear()
        r.humanoid:MoveTo(r.root.Position + Vector3.new(14, 0, 0))
        frames(60)
        w.report(label .. " walk H", "^H")
        w.clear()
        frames(60)
        w.parts({ r.root, r.floor })
        r.humanoid.Jump = true
        frames(90)
        w.order(label .. " jump")
        w.report(label .. " jump")
        done(r, w)
    end

    x += 80
    local label = "BE-402 " .. side .. " " .. kind
    local r = rig(kind, x)
    local w = watch(r)
    frames(120)
    local arm = r.model:FindFirstChild("Right Arm") or r.model.RightLowerArm
    w.parts({ r.root, arm })
    local s = sensor("Sensor", arm.Position + Vector3.new(0.3, 0, 0), Vector3.new(0.4, 0.4, 0.4))
    s.Touched:Connect(function(other)
        table.insert(w.events, "Sensor(" .. other.Name .. ")")
    end)
    w.clear()
    frames(30)
    w.order(label .. " sensor")
    w.report(label .. " sensor")
    s:Destroy()

    local function probe(case, prepare, filter)
        prepare()
        frames(5)
        w.clear()
        local t = sensor("Sensor", arm.Position + Vector3.new(0.3, 0, 0), Vector3.new(0.4, 0.4, 0.4))
        frames(30)
        w.report(label .. " " .. case, filter or "Sensor")
        t:Destroy()
        frames(10)
    end
    probe("limb cantouch off", function() arm.CanTouch = false end)
    probe("limb cancollide off", function() arm.CanTouch = true arm.CanCollide = false end)
    w.clear()
    local t = part(workspace, "Sensor", Vector3.new(0.4, 0.4, 0.4), arm.Position + Vector3.new(0.3, 0, 0), true)
    t.CanCollide = false
    t.CanTouch = false
    frames(30)
    w.report(label .. " other cantouch off", "Sensor")
    t:Destroy()
    frames(10)

    w.clear()
    local accessory = Instance.new("Accessory")
    accessory.Name = "Hat"
    local handle = Instance.new("Part")
    handle.Name = "Handle"
    handle.Size = Vector3.new(1, 1, 1)
    handle.CanCollide = false
    handle.Massless = true
    handle.CFrame = arm.CFrame + Vector3.new(2, 0, 0)
    handle.Parent = accessory
    local weld = Instance.new("WeldConstraint")
    weld.Part0, weld.Part1 = handle, arm
    weld.Parent = handle
    accessory.Parent = r.model
    local inside = sensor("Glued", arm.Position + Vector3.new(0, 0, 0), Vector3.new(0.5, 0.5, 0.5))
    inside.Anchored = false
    inside.Massless = true
    inside.Parent = r.model
    local w2 = Instance.new("WeldConstraint")
    w2.Part0, w2.Part1 = inside, arm
    w2.Parent = inside
    frames(40)
    w.report(label .. " own parts", "^H")
    w.clear()
    local far = sensor("Outside", handle.Position, Vector3.new(0.4, 0.4, 0.4))
    frames(30)
    w.report(label .. " accessory touched", "Outside")
    far:Destroy()
    accessory:Destroy()
    inside:Destroy()
    frames(10)

    local tool = Instance.new("Tool")
    local grip = Instance.new("Part")
    grip.Name = "Handle"
    grip.Size = Vector3.new(1, 1, 3)
    grip.CanCollide = false
    grip.CFrame = arm.CFrame + Vector3.new(0, -1, 0)
    grip.Parent = tool
    w.clear()
    tool.Parent = r.model
    frames(40)
    w.report(label .. " tool held", "^H")
    w.clear()
    local at = sensor("Outside", grip.Position + grip.CFrame.LookVector * 1.4, Vector3.new(0.4, 0.4, 0.4))
    frames(30)
    w.report(label .. " tool touched", "Outside")
    at:Destroy()
    tool:Destroy()
    frames(10)

    w.clear()
    local wall = part(workspace, "Wall", Vector3.new(1, 12, 8), r.root.Position + Vector3.new(6, 1, 0), true)
    r.humanoid:MoveTo(r.root.Position + Vector3.new(12, 0, 0))
    frames(80)
    w.report(label .. " wall", "Wall")
    wall:Destroy()
    r.humanoid:MoveTo(r.root.Position)
    frames(20)

    r.humanoid.Health = 0
    frames(10)
    log(label, "dead state", r.humanoid:GetState().Name)
    probe("dead", function() end)
    done(r, w)
end
log("done")
