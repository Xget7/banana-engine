local std = ...
local task, coroutine, warn, error = std.task, std.coroutine, std.warn, std.error
return function(self, name, timeOut)
    if name == nil then
        error("Argument 1 missing or nil", 2)
    end
    name = std.string_argument(name)
    local found = self:FindFirstChild(name)
    if found then
        return found
    end
    local thread = coroutine.running()
    local done = false
    local conn, warnTask, timeoutTask
    local function finish(value)
        if done then return end
        done = true
        conn:Disconnect()
        if warnTask then task.cancel(warnTask) end
        if timeoutTask then task.cancel(timeoutTask) end
        task.spawn(thread, value)
    end
    conn = self.ChildAdded:Connect(function(child)
        if child.Name == name and (self.ClassName ~= "DataModel" or self:FindFirstChild(name)) then
            finish(child)
        end
    end)
    if timeOut and timeOut ~= math.huge then
        timeoutTask = task.delay(timeOut, function(value)
            -- The timer is running: clearing it first keeps finish from
            -- cancelling its own thread, which task.cancel rejects.
            timeoutTask = nil
            finish(value)
        end)
    elseif not timeOut then
        warnTask = task.delay(5, function()
            warnTask = nil
            if not done then
                warn(("Infinite yield possible on '%s:WaitForChild(\"%s\")'"):format(self:GetFullName(), name))
            end
        end)
    end
    return coroutine.yield()
end
