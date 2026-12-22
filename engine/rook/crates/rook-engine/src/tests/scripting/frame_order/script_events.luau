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
local function watch(target, signal, tag)
    local connection
    connection = target[signal]:Connect(function(...) note(tag) end)
    table.insert(made, { Destroy = function() connection:Disconnect() end } :: any)
end
run("place signals", function()
    local clone = make("a")
    watch(parent, "ChildAdded", "ChildAdded")
    watch(parent, "DescendantAdded", "DescendantAdded")
    watch(workspace.Parent, "DescendantAdded", "game DescendantAdded")
    watch(clone, "AncestryChanged", "AncestryChanged")
    watch(clone, "Changed", "Changed")
    clone.Parent = parent
end)
run("enable signals", function()
    local clone = make("a")
    clone.Disabled = true
    clone.Parent = parent
    watch(clone, "Changed", "Changed")
    local connection = clone:GetPropertyChangedSignal("Disabled"):Connect(function() note("Disabled changed") end)
    clone.Disabled = false
    connection:Disconnect()
end)
run("folder signals", function()
    local folder = Instance.new("Folder")
    table.insert(made, folder)
    local a, b = make("a"), make("b")
    a.Parent = folder
    b.Parent = a
    watch(parent, "DescendantAdded", "DescendantAdded")
    watch(a, "AncestryChanged", "a AncestryChanged")
    watch(b, "AncestryChanged", "b AncestryChanged")
    folder.Parent = parent
end)
run("handler destroys", function()
    local clone = make("a")
    local connection = parent.ChildAdded:Connect(function(child) child:Destroy() note("destroyed") end)
    clone.Parent = parent
    connection:Disconnect()
end)
run("handler moves it to nil", function()
    local clone = make("a")
    local connection
    connection = parent.ChildAdded:Connect(function(child)
        connection:Disconnect()
        child.Parent = nil
        note("removed")
        child.Parent = parent
        note("back")
    end)
    clone.Parent = parent
end)
run("destroys itself", function()
    local clone = make("a")
    clone.Parent = parent
    note(tostring(clone.Parent == parent))
end)
run("deep chain", function()
    local a = make("a", { Child = "b" })
    watch(parent, "ChildAdded", "ChildAdded")
    a.Parent = parent
end)
local count = 0
for _ = 1, 3 do
    local clone = make("x")
    for _ = 1, 40 do
        local child = make("x")
        child.Parent = clone
    end
    table.clear(seen)
    clone.Parent = parent
    count += #seen
    clone:Destroy()
end
log("scripts started inside the assignment", count)
_G.RelayOrder = nil
