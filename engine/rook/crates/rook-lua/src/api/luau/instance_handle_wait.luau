local std = ...
local task = std.task
return function(handle, timeOut)
    local waited = 0
    while true do
        local target = handle:Get()
        if target or (timeOut and waited >= timeOut) then
            return target
        end
        waited += task.wait()
    end
end
