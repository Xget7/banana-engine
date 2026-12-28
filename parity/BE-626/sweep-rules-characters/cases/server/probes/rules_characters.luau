local offset = 1

local server = game:GetService("RunService"):IsServer()
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local things = {}

local function clean(v)
    local t = tostring(v)
    t = string.gsub(t, "^[^\n]-:%d+: ", "")
    t = string.gsub(t, "%s+", " ")
    t = string.gsub(t, "%x%x%x%x%x%x%x%x%-%x%x%x%x%-%x%x%x%x%-%x%x%x%x%-%x%x%x%x%x%x%x%x%x%x%x%x", "<guid>")
    t = string.gsub(t, "0x%x+", "<addr>")
    return string.sub(t, 1, 150)
end

local function num(n)
    local s = string.format("%.2f", n)
    s = string.gsub(string.gsub(s, "0+$", ""), "%.$", "")
    return s == "-0" and "0" or s
end

local function vec(v) return num(v.X) .. "," .. num(v.Y) .. "," .. num(v.Z) end

local function show(v)
    local t = typeof(v)
    if t == "number" then return num(v) end
    if t == "Vector3" then return vec(v) end
    if t == "Instance" then return v.ClassName end
    if t == "table" then
        local n = 0
        for _ in v do n += 1 end
        return "table n=" .. n
    end
    if t == "function" or t == "thread" or t == "userdata" or t == "buffer" then return t end
    return clean(v)
end

local function frames(n)
    for _ = 1, n or 3 do task.wait() end
end

local function new(class, props, parent)
    local thing = Instance.new(class)
    for k, v in props or {} do thing[k] = v end
    if parent then thing.Parent = parent end
    things[#things + 1] = thing
    return thing
end

local function group(name, body)
    local ok, problem = pcall(body)
    if not ok then log(name, "group err", clean(problem)) end
    for i = #things, 1, -1 do pcall(function() things[i]:Destroy() end) end
    table.clear(things)
end

local function try(name, fn, limit)
    local packed
    local thread = task.spawn(function() packed = table.pack(pcall(fn)) end)
    local from = os.clock()
    while not packed and os.clock() - from < (limit or 1) do task.wait() end
    if not packed then
        pcall(task.cancel, thread)
        return log(name, "pending")
    end
    local out = {}
    for i = 2, packed.n do out[#out + 1] = packed[1] and show(packed[i]) or clean(packed[i]) end
    log(name, packed[1] and "ok" or "err", table.concat(out, " "))
end

local function record(signal, map)
    local seen = { n = 0 }
    local ok, connection = pcall(function()
        return signal():Connect(function(...)
            seen.n += 1
            if seen.n <= 6 then seen[#seen + 1] = map and map(...) or "x" end
        end)
    end)
    if not ok then seen.err = clean(connection) end
    seen.connection = ok and connection or nil
    return seen
end

local function text(seen)
    if seen.err then return "err " .. seen.err end
    return "n=" .. seen.n .. " " .. table.concat(seen, " ")
end

local base = CFrame.new(20000 + offset * 500, 300, -20000)
local function at(x, y, z) return base * CFrame.new(x or 0, y or 0, z or 0) end
local function part(x, y, z, props, parent)
    local p = new("Part", { Anchored = true, Size = Vector3.new(4, 4, 4), CFrame = at(x, y, z) })
    for k, v in props or {} do p[k] = v end
    p.Parent = parent or workspace
    return p
end

local function rig(x, y, arm, floored)
    local model = new("Model", { Name = "RuleRig" })
    if floored ~= false then part(x, -6, 0, { Size = Vector3.new(30, 1, 30), Name = "RuleFloor" }) end
    local function limb(name, dx, dy, size)
        return part(x + dx, y + dy, 0, { Name = name, Size = size, Anchored = false }, model)
    end
    local root = limb("HumanoidRootPart", 0, 0, Vector3.new(2, 2, 1))
    local torso = limb("Torso", 0, 0, Vector3.new(2, 2, 1))
    torso.CanCollide = false
    local head = limb("Head", 0, 1.5, Vector3.new(2, 1, 1))
    new("Motor6D", { Name = "RootJoint", Part0 = root, Part1 = torso }, root)
    new("Motor6D", { Name = "Neck", Part0 = torso, Part1 = head, C0 = CFrame.new(0, 1, 0), C1 = CFrame.new(0, -0.5, 0) }, torso)
    if arm then
        local right = limb("Right Arm", 1.5, 0, Vector3.new(1, 2, 1))
        right.CanCollide = false
        new("Motor6D", { Name = "Right Shoulder", Part0 = torso, Part1 = right, C0 = CFrame.new(1, 0.5, 0), C1 = CFrame.new(-0.5, 0.5, 0) }, torso)
    end
    local humanoid = new("Humanoid", {}, model)
    model.PrimaryPart = root
    model.Parent = workspace
    return model, humanoid, root
end


local function tool_case(name, arm, handle, who)
    group(name, function()
        local humanoid, model
        if who == "character" then
            local player = Players:GetPlayers()[1]
            model = player.Character or player.CharacterAdded:Wait()
            humanoid = model:WaitForChild("Humanoid", 3)
        else
            model, humanoid = rig(0, 0, arm)
        end
        local tool = new("Tool", { Name = "RuleTool", RequiresHandle = handle })
        if handle then
            part(10, -5, 0, { Name = "Handle", Size = Vector3.new(1, 1, 1), Anchored = false }, tool).CanCollide = false
        end
        tool.Parent = workspace
        frames(10)
        local e = record(function() return tool.Equipped end, function(mouse) return show(mouse) end)
        local u = record(function() return tool.Unequipped end)
        local a = record(function() return tool.Activated end)
        local d = record(function() return tool.Deactivated end)
        local anc = record(function() return tool.AncestryChanged end)
        humanoid:EquipTool(tool)
        frames(5)
        log(name, "after equip", "inside", tostring(tool.Parent == model), "equipped", text(e), "ancestry", text(anc))
        tool:Activate()
        frames(3)
        log(name, "after activate", text(a))
        tool:Deactivate()
        frames(3)
        log(name, "after deactivate", text(d))
        humanoid:UnequipTools()
        frames(5)
        log(name, "after unequip", "unequipped", text(u))
        tool.Parent = workspace
    end)
end
tool_case("BE-402 tool npc noarm nohandle", false, false)
tool_case("BE-402 tool npc noarm handle", false, true)
tool_case("BE-402 tool npc arm handle", true, true)
tool_case("BE-402 tool character handle", false, true, "character")
tool_case("BE-402 tool character nohandle", false, false, "character")

group("BE-402 tool loose", function()
    local tool = new("Tool", { RequiresHandle = false }, workspace)
    local a = record(function() return tool.Activated end)
    tool:Activate()
    frames(3)
    log("BE-402 tool loose activate", text(a))
end)

local function seat_case(name, class, dx)
    group(name, function()
        local model, humanoid, root = rig(0, 0)
        local seat = new(class, { Anchored = true, CFrame = at(0, 0, dx) }, workspace)
        frames(20)
        local ok, problem = pcall(function() seat:Sit(humanoid) end)
        log(name, "call", ok and "ok" or clean(problem))
        for _, n in { 0, 1, 4, 25 } do
            frames(n)
            log(name, "after " .. n, "occupant", tostring(seat.Occupant == humanoid), "sit", tostring(humanoid.Sit), "dist", num((root.Position - seat.Position).Magnitude))
        end
    end)
end
seat_case("BE-402 Seat near", "Seat", 8)
seat_case("BE-402 VehicleSeat near", "VehicleSeat", 8)
seat_case("BE-402 VehicleSeat far", "VehicleSeat", 16)
seat_case("BE-402 Seat far", "Seat", 16)

group("BE-402 distance", function()
    local player = Players:GetPlayers()[1]
    local character = player.Character or player.CharacterAdded:Wait()
    local root = character:WaitForChild("HumanoidRootPart", 3)
    local head = character:WaitForChild("Head", 3)
    frames(30)
    log("BE-402 distance character has", "root", tostring(root ~= nil), "head", tostring(head ~= nil), "primary", character.PrimaryPart and character.PrimaryPart.Name or "nil")
    if not root then return end
    head = head or root
    log("BE-402 distance head above root", num(head.Position.Y - root.Position.Y))
    for _, spec in { { "root", root.Position }, { "head", head.Position }, { "root+10x", root.Position + Vector3.new(10, 0, 0) } } do
        try("BE-402 distance from " .. spec[1], function() return player:DistanceFromCharacter(spec[2]) end)
    end
end)

local function touched_case(name, props, drop)
    group(name, function()
        local floor = part(0, -12, 0, { Size = Vector3.new(30, 1, 30), Name = "RuleBase" })
        for k, v in props do floor[k] = v end
        local model, humanoid, root = rig(0, -12 + 0.5 + drop, false, false)
        local t = record(function() return humanoid.Touched end, function(a, b) return a.Name .. ">" .. (b and b.Name or "nil") end)
        local pt = record(function() return root.Touched end, function(a) return a.Name end)
        frames(60)
        log(name, "humanoid", text(t))
        log(name, "root part", text(pt))
    end)
end
touched_case("BE-402 touched on floor", {}, 1)
touched_case("BE-402 touched after drop", {}, 6)
touched_case("BE-402 touched cantouch false floor", { CanTouch = false }, 6)

local function fall_case(name, rise)
    group(name, function()
        local model, humanoid, root = rig(0, -3.5)
        frames(60)
        local f = record(function() return humanoid.FreeFalling end, function(active) return tostring(active) end)
        local s = record(function() return humanoid.StateChanged end, function(_, state) return state.Name end)
        root.CFrame += Vector3.new(0, rise, 0)
        task.wait(0.4)
        log(name, "at 0.4", "freefalling", text(f), "states", text(s))
        task.wait(1.6)
        log(name, "at 2", "freefalling", text(f), "states", text(s))
    end)
end
fall_case("BE-402 freefall rise 4", 4)
fall_case("BE-402 freefall rise 15", 15)
fall_case("BE-402 freefall rise 60", 60)

log("done")
