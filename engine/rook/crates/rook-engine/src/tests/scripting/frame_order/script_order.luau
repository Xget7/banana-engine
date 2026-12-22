-- A clone of this script runs the branch below when it starts.
local RunService = game:GetService("RunService")
if script:GetAttribute("Tag") then
    local note = _G.RelayOrder
    local tag = script:GetAttribute("Tag")
    note(tag)
    task.defer(note, tag .. " deferred")
    local child = script:GetAttribute("Child")
    if child then
        local clone = script:Clone()
        clone:SetAttribute("Tag", child)
        clone:SetAttribute("Child", nil)
        clone.Parent = script.Parent
        note(tag .. " after parenting")
    end
    if script:GetAttribute("Waits") then
        task.wait()
        note(tag .. " resumed")
    end
    return
end
local seen = {}
_G.RelayOrder = function(text) table.insert(seen, text) end
local function note(text) table.insert(seen, text) end
local made = {}
local function make(tag, attributes)
    local clone = script:Clone()
    clone:SetAttribute("Tag", tag)
    for name, value in attributes or {} do clone:SetAttribute(name, value) end
    table.insert(made, clone)
    return clone
end
local parent = script.Parent
local function run(label, act)
    for _, where in { "Heartbeat", "PreSimulation", "wait" } do
        table.clear(seen)
        if where == "wait" then task.wait() else RunService[where]:Wait() end
        local done = RunService.Heartbeat:Connect(function() note("H") end)
        local ok, err = pcall(act)
        if not ok then note("error " .. err) end
        note("end")
        for _ = 1, 3 do RunService.PreAnimation:Wait() end
        done:Disconnect()
        for _, clone in made do clone:Destroy() end
        table.clear(made)
        log(label, "in", where, "|", table.concat(seen, ", "))
    end
end
run("parent", function() make("a").Parent = parent end)
run("parent then statement", function()
    make("a").Parent = parent
    note("next")
    task.defer(note, "main deferred")
end)
run("defer then parent", function()
    task.defer(note, "main deferred")
    make("a").Parent = parent
end)
run("two scripts", function()
    make("a").Parent = parent
    make("b").Parent = parent
end)
run("folder of two", function()
    local folder = Instance.new("Folder")
    table.insert(made, folder)
    make("a").Parent = folder
    make("b").Parent = folder
    folder.Parent = parent
end)
run("nested", function() make("a", { Child = "b" }).Parent = parent end)
run("destroyed at once", function()
    local clone = make("a")
    clone.Parent = parent
    clone:Destroy()
end)
run("moved out at once", function()
    local clone = make("a")
    clone.Parent = parent
    clone.Parent = nil
end)
run("moved out and back", function()
    local clone = make("a")
    clone.Parent = parent
    clone.Parent = nil
    clone.Parent = parent
end)
run("disabled at once", function()
    local clone = make("a")
    clone.Parent = parent
    clone.Disabled = true
end)
run("enabled", function()
    local clone = make("a")
    clone.Disabled = true
    clone.Parent = parent
    note("placed")
    clone.Disabled = false
    note("next")
end)
run("toggled", function()
    local clone = make("a")
    clone.Parent = parent
    clone.Disabled = true
    clone.Disabled = false
end)
run("in task.spawn", function()
    task.spawn(function()
        make("a").Parent = parent
        note("spawn end")
    end)
end)
run("in task.defer", function()
    task.defer(function()
        make("a").Parent = parent
        note("defer end")
    end)
    task.defer(note, "second defer")
end)
run("in an event", function()
    local event = Instance.new("BindableEvent")
    event.Event:Connect(function()
        make("a").Parent = parent
        note("handler end")
    end)
    event:Fire()
    note("fired")
    event:Destroy()
end)
run("waits", function() make("a", { Waits = true }).Parent = parent end)
run("changed after parenting", function()
    local clone = make("a")
    clone.Parent = parent
    clone:SetAttribute("Tag", "late")
end)
_G.RelayOrder = nil
