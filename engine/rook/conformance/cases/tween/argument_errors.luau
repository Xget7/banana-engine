-- Valid and invalid arguments for GetValue and TweenInfo.new.
local TweenService = game:GetService("TweenService")
local function attempt(name, callback)
    local result = table.pack(pcall(callback))
    for i = 1, result.n do
        result[i] = string.gsub(tostring(result[i]), "^[^\n]-:%d+: ", "")
    end
    log(name, table.concat(result, " "))
end
local quad, out = Enum.EasingStyle.Quad, Enum.EasingDirection.Out
attempt("value", function() return TweenService:GetValue(0.5, quad, out) end)
attempt("value names", function() return TweenService:GetValue(0.5, "Quad", "Out") end)
attempt("value numbers", function() return TweenService:GetValue(0.5, 3, 1) end)
attempt("value numeric string", function() return TweenService:GetValue("0.5", quad, out) end)
attempt("value no alpha", function() return TweenService:GetValue(nil, quad, out) end)
attempt("value table alpha", function() return TweenService:GetValue({}, quad, out) end)
attempt("value no style", function() return TweenService:GetValue(0.5) end)
attempt("value no direction", function() return TweenService:GetValue(0.5, quad) end)
attempt("value bad name", function() return TweenService:GetValue(0.5, "Nope", out) end)
attempt("value bad number", function() return TweenService:GetValue(0.5, 99, out) end)
attempt("value other enum", function() return TweenService:GetValue(0.5, out, out) end)
attempt("value Bezier", function() return TweenService:GetValue(0.5, Enum.EasingStyle.Bezier, out) end)
attempt("value Spring", function() return TweenService:GetValue(0.5, Enum.EasingStyle.Spring, out) end)
local function info(...)
    local args = table.pack(...)
    return function()
        local v = TweenInfo.new(table.unpack(args, 1, args.n))
        return v.Time, v.EasingStyle.Name, v.EasingDirection.Name, v.RepeatCount, v.Reverses, v.DelayTime
    end
end
attempt("info names", info(1, "Sine", "In"))
attempt("info numbers", info(1, 1, 0))
attempt("info bad name", info(1, "Nope"))
attempt("info other enum", info(1, out))
attempt("info bad direction", info(1, quad, "Nope"))
attempt("info fraction repeat", info(1, quad, out, 1.7))
attempt("info number reverses", info(1, quad, out, 0, 1))
attempt("info negative time", info(-1))
attempt("info negative delay", info(1, quad, out, 0, false, -1))
attempt("info string time", info("x"))
attempt("info Bezier", info(1, Enum.EasingStyle.Bezier))
attempt("info Spring", info(1, Enum.EasingStyle.Spring))
