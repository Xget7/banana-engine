local keys, methods, method_names, get, method_name, not_member = ...
return function(self, ...)
    local key = method_name()
    if method_names[key] then
        local method = methods[self][key]
        if method ~= nil then
            return method(self, ...)
        end
    end
    local member = get(self, key)
    if type(member) ~= "function" then
        error(not_member(keys[self], key), 0)
    end
    return member(self, ...)
end
