-- TweenService:GetValue for every easing style and direction, sampled at
-- fixed points. Pins down the exact curve constants.
local TweenService = game:GetService("TweenService")
local function format(v)
    return string.format("%.6f", if math.abs(v) < 0.0000005 then 0 else v)
end
for _, style in Enum.EasingStyle:GetEnumItems() do
    for _, direction in Enum.EasingDirection:GetEnumItems() do
        local samples = {}
        local ok = pcall(function()
            for i = 0, 10 do
                samples[#samples + 1] = format(TweenService:GetValue(i / 10, style, direction))
            end
        end)
        log(style.Name, direction.Name, if ok then table.concat(samples, " ") else "rejected")
    end
end
for _, style in { Enum.EasingStyle.Back, Enum.EasingStyle.Elastic, Enum.EasingStyle.Bounce } do
    local value = TweenService:GetValue(0, style, Enum.EasingDirection.In)
    log("signed zero", style.Name, value == 0, value == 0 and 1 / value < 0)
end
