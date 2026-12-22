local TweenService = game:GetService("TweenService")
local function format(value)
    return string.format("%.6f", if value == 0 then 0 else value)
end
local function info(name, value)
    log("info", name, value.Time, value.EasingStyle.Name, value.EasingDirection.Name, value.RepeatCount, value.Reverses, value.DelayTime)
end
info("default", TweenInfo.new())
info("custom", TweenInfo.new(0.5, Enum.EasingStyle.Sine, Enum.EasingDirection.In, 2, true, 0.25))
for _, style in ipairs({ "Linear", "Sine", "Back", "Quad", "Quart", "Quint", "Bounce", "Elastic", "Exponential", "Circular", "Cubic", "Bezier", "Spring" }) do
    for _, direction in ipairs({ "In", "Out", "InOut" }) do
        local samples = {}
        local ok = pcall(function()
            for _, alpha in ipairs({ 0, 0.25, 0.5, 0.75, 1 }) do
                table.insert(samples, format(TweenService:GetValue(alpha, Enum.EasingStyle[style], Enum.EasingDirection[direction])))
            end
        end)
        log("value", style, direction, if ok then table.concat(samples, " ") else "error")
    end
end
log("clamp", format(TweenService:GetValue(-0.5, Enum.EasingStyle.Quad, Enum.EasingDirection.In)), format(TweenService:GetValue(1.5, Enum.EasingStyle.Quad, Enum.EasingDirection.In)))
for _, name in ipairs({ "Bezier", "Spring" }) do
    log("reject", name, "GetValue", (pcall(TweenService.GetValue, TweenService, 0.5, Enum.EasingStyle[name], Enum.EasingDirection.In)))
    log("reject", name, "TweenInfo.new", (pcall(TweenInfo.new, 1, Enum.EasingStyle[name])))
end
