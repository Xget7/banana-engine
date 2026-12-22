local RunService = game:GetService("RunService")
local LogService = game:GetService("LogService")
local serial = 0
local function marker(label)
    serial += 1
    return "relay-" .. label .. "-" .. serial .. "-end"
end
local function history(text)
    local found = 0
    for _, entry in LogService:GetLogHistory() do
        if string.find(entry.message, text, 1, true) then
            found += 1
        end
    end
    return found
end
local function yield(waiter)
    local thread = coroutine.running()
    waiter(function() task.spawn(thread) end)
    coroutine.yield()
end

do
    local ran = false
    local event = Instance.new("BindableEvent")
    event.Event:Connect(function() ran = true end)
    event:Fire()
    log("signal mode", if ran then "immediate" else "deferred")
    task.wait()
    event:Destroy()
end

do
    local text = marker("inline")
    print(text)
    log("inline next statement", history(text))
    yield(function(resume) task.defer(resume) end)
    log("inline after defer", history(text))
    task.wait()
    log("inline after wait", history(text))
end

do
    local text = marker("twice")
    print(text)
    print(text)
    log("twice next statement", history(text))
    task.wait()
    log("twice after wait", history(text))
end

do
    local text = marker("deferred")
    local inside, nested
    yield(function(resume)
        task.defer(function()
            print(text)
            inside = history(text)
            task.defer(function()
                nested = history(text)
                resume()
            end)
        end)
    end)
    log("deferred inside", inside, "nested defer", nested, "main after", history(text))
    task.wait()
    log("deferred after wait", history(text))
end

do
    local text = marker("bindable")
    local inside
    local event = Instance.new("BindableEvent")
    event.Event:Connect(function()
        print(text)
        inside = history(text)
    end)
    event:Fire()
    log("bindable after fire", tostring(inside), history(text))
    task.wait()
    log("bindable after wait", tostring(inside), history(text))
    event:Destroy()
end

for _, signal in { "PreSimulation", "PostSimulation", "Heartbeat" } do
    local text = marker(signal)
    local inside, later
    yield(function(resume)
        RunService[signal]:Once(function()
            print(text)
            inside = history(text)
            RunService.Heartbeat:Once(function()
                later = history(text)
                resume()
            end)
        end)
    end)
    log(signal, "inside", inside, "next Heartbeat handler", later, "main after", history(text))
    task.wait()
    log(signal, "after wait", history(text))
end

do
    local seen = {}
    local connection = LogService.MessageOut:Connect(function(message, kind)
        local text = string.match(message, "relay%-out%-%d+%-end")
        if text then
            table.insert(seen, kind.Name .. " history " .. history(text))
        end
    end)
    local text = marker("out")
    print(text)
    log("out next statement", #seen, history(text))
    yield(function(resume) task.defer(resume) end)
    log("out after defer", #seen, table.concat(seen, " | "))
    task.wait()
    log("out after wait", #seen, table.concat(seen, " | "))
    table.clear(seen)
    text = marker("out")
    warn(text)
    task.wait()
    log("out warn", #seen, table.concat(seen, " | "))
    table.clear(seen)
    text = marker("out")
    task.spawn(error, text, 0)
    log("out error next statement", #seen, history(text))
    task.wait()
    log("out error", #seen, table.concat(seen, " | "), history(text))
    table.clear(seen)
    local first, second = marker("out"), marker("out")
    print(first)
    print(second)
    task.wait()
    log("out two prints", #seen, table.concat(seen, " | "))
    connection:Disconnect()
end

do
    local order = {}
    local a = LogService.MessageOut:Connect(function(message)
        local found = string.match(message, "relay%-order%-%d+%-(%a+)%-end")
        if found then table.insert(order, "A:" .. found) end
    end)
    local b = LogService.MessageOut:Connect(function(message)
        local found = string.match(message, "relay%-order%-%d+%-(%a+)%-end")
        if found then table.insert(order, "B:" .. found) end
    end)
    serial += 1
    print("relay-order-" .. serial .. "-one-end")
    print("relay-order-" .. serial .. "-two-end")
    task.wait()
    log("order two handlers", table.concat(order, " "))
    a:Disconnect()
    b:Disconnect()
end

do
    local calls, printed = {}, false
    local inner = marker("inner")
    local outer = marker("outer")
    local connection = LogService.MessageOut:Connect(function(message)
        if string.find(message, outer, 1, true) then
            table.insert(calls, "outer")
            if not printed then
                printed = true
                print(inner)
                table.insert(calls, "printed history " .. history(inner))
            end
        elseif string.find(message, inner, 1, true) then
            table.insert(calls, "inner")
        end
    end)
    print(outer)
    task.wait()
    task.wait()
    log("print inside handler", table.concat(calls, " | "), "history", history(inner))
    connection:Disconnect()
end
