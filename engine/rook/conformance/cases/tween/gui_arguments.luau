-- A legacy GUI tween call that is refused, and calls of one legacy method
-- while another runs.
local function attempt(name, callback)
    local result = table.pack(pcall(callback))
    for i = 1, result.n do
        result[i] = string.gsub(tostring(result[i]), "^[^\n]-:%d+: ", "")
    end
    log(name, table.concat(result, " "))
end
local out, linear = Enum.EasingDirection.Out, Enum.EasingStyle.Linear
local goal, other = UDim2.fromOffset(30, 40), UDim2.fromOffset(70, 80)
local gui = Instance.new("ScreenGui")
gui.Parent = workspace
local function frame()
    local f = Instance.new("Frame")
    f.Size = UDim2.fromOffset(10, 10)
    f.Parent = gui
    return f
end
for _, case in {
    { "control", other, linear, true },
    { "bezier", other, Enum.EasingStyle.Bezier, true },
    { "spring", other, Enum.EasingStyle.Spring, true },
    { "bad style", other, "Nope", true },
    { "number goal", 5, linear, true },
    { "no goal", nil, linear, true },
    { "vector goal", Vector2.one, linear, true },
} do
    local f, events = frame(), {}
    f:TweenPosition(goal, out, linear, 0.3, true, function(state) table.insert(events, state.Name) end)
    task.wait()
    attempt(case[1], function() return f:TweenPosition(case[2], out, case[3], 0.3, case[4]) end)
    task.wait(0.8)
    log(case[1], "settled", f.Position, table.concat(events, ","))
    f:Destroy()
end
for _, override in { false, true } do
    local f, events = frame(), {}
    f:TweenPosition(goal, out, linear, 0.3, true, function(state) table.insert(events, "position:" .. state.Name) end)
    task.wait()
    log("size over position", override, f:TweenSize(other, out, linear, 0.3, override, function(state)
        table.insert(events, "size:" .. state.Name)
    end))
    task.wait(0.8)
    log("size over position settled", override, f.Position == goal, f.Size, table.concat(events, ","))
    f:Destroy()
end
gui:Destroy()
