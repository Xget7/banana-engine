local events = {}
local function part(name, size, position, anchored)
    local p = Instance.new("Part")
    p.Name, p.Size, p.Position, p.Anchored = name, size, position, anchored
    p.Parent = workspace
    return p
end
local function frames(n) for _ = 1, n do task.wait() end end
local function say(label)
    log("BE-626", label, if #events == 0 then "none" else table.concat(events, " "))
    table.clear(events)
end
part("Floor", Vector3.new(60, 1, 20), Vector3.new(0, 799.5, 0), true)
local lava = part("Lava", Vector3.new(6, 1, 6), Vector3.new(0, 800.5, 0), true)
local pool = part("Pool", Vector3.new(6, 6, 6), Vector3.new(20, 803, 0), true)
pool.CanCollide = false
for _, spot in { { "resting", 0, lava, 802 }, { "inside", 20, pool, 801 } } do
    local label, zone = spot[1], spot[3]
    local box = part("Box", Vector3.new(2, 2, 2), Vector3.new(spot[2], spot[4], 0), false)
    zone.Touched:Connect(function(o) table.insert(events, "touch:" .. o.Name) end)
    zone.TouchEnded:Connect(function(o) table.insert(events, "end:" .. o.Name) end)
    frames(60)
    say(label .. " settle")
    local hat = Instance.new("Part")
    hat.Name, hat.Size, hat.Massless, hat.CanCollide = "Hat", Vector3.one, true, false
    hat.CFrame = box.CFrame * CFrame.new(0, 8, 0)
    local weld = Instance.new("WeldConstraint")
    weld.Part0, weld.Part1 = box, hat
    weld.Parent = hat
    hat.Parent = workspace
    frames(30)
    say(label .. " weld")
    hat:Destroy()
    frames(30)
    say(label .. " unweld")
    local anchor = zone.CFrame * CFrame.new(0, 12, 0)
    local lid = part("Lid", Vector3.one, anchor.Position, false)
    local hold = Instance.new("WeldConstraint")
    hold.Part0, hold.Part1 = zone, lid
    hold.Parent = lid
    frames(30)
    say(label .. " weld to the anchored part")
    lid:Destroy()
    frames(30)
    say(label .. " unweld from the anchored part")
    box.Size = Vector3.new(2, 2, 2.5)
    frames(30)
    say(label .. " resize")
    box.CanCollide = false
    box.Anchored = true
    frames(30)
    say(label .. " anchor")
end
log("done")
