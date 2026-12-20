-- TweenService:GetValue at the ends of every easing style and direction,
-- with samples outside 0..1 to pin the clamp. Endpoints must be 0 and 1;
-- the values around them show whether the clamp happens before easing.
-- Bezier and Spring are rejected (Creator Hub), logged as "error" without
-- the message wording.
local TweenService = game:GetService("TweenService")
local function format(v)
    -- -0 and 0 are the same endpoint; print them the same way.
    if v == 0 then v = 0 end
    return string.format("%.6f", v)
end
local function sample(alpha, style, direction)
    local ok, value = pcall(function()
        return TweenService:GetValue(alpha, style, direction)
    end)
    if not ok then
        return "error"
    end
    return format(value)
end
for _, style in Enum.EasingStyle:GetEnumItems() do
    for _, direction in Enum.EasingDirection:GetEnumItems() do
        log(
            style.Name,
            direction.Name,
            "start", sample(0, style, direction),
            "quarter", sample(0.25, style, direction),
            "mid", sample(0.5, style, direction),
            "three", sample(0.75, style, direction),
            "finish", sample(1, style, direction),
            "below", sample(-0.5, style, direction),
            "above", sample(1.5, style, direction)
        )
    end
end
