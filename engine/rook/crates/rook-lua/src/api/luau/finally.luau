local resume, close, status, select, type, typeof, pcall, error = ...

local finalizers = setmetatable({}, { __mode = "k" })

local function run(co, state, ...)
    local list = finalizers[co]
    finalizers[co] = nil
    for at = #list, 1, -1 do
        local ok, problem = pcall(list[at], state, ...)
        if not ok then
            return false, problem
        end
    end
    return true
end

local function settle(co, ok, ...)
    if finalizers[co] and status(co) == "dead" then
        local ran, problem = run(co, ok and "finished" or "error", ...)
        if not ran then
            return false, problem
        end
    end
    return ok, ...
end

local function finally(...)
    local co, callback = ...
    if select("#", ...) == 0 then
        error("missing argument #1 to 'finally' (thread expected)", 2)
    elseif type(co) ~= "thread" then
        error(`invalid argument #1 to 'finally' (thread expected, got {typeof(co)})`, 2)
    elseif callback == nil then
        error("missing argument #2", 2)
    elseif status(co) == "dead" then
        error("cannot register a finalizer on dead coroutine", 0)
    end
    local list = finalizers[co]
    if not list then
        list = {}
        finalizers[co] = list
    end
    list[#list + 1] = callback
end

return {
    finalizers = finalizers,
    run = run,
    finally = finally,
    resume = function(...)
        return settle((...), resume(...))
    end,
    close = function(...)
        local co = ...
        if not finalizers[co] then
            return close(...)
        end
        local ok, problem = close(...)
        if ok and finalizers[co] then
            local ran, failure = run(co, "cancelled")
            if not ran then
                return false, failure
            end
        end
        if ok then
            return true
        end
        return false, problem
    end,
}
