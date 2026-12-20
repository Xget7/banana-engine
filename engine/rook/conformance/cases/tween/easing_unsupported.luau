-- TweenService:GetValue and TweenInfo.new reject EasingStyle.Bezier and
-- EasingStyle.Spring (Creator Hub: TweenService:GetValue and TweenInfo.new
-- both raise an error for them). Logs only whether the call failed, since
-- the message wording is not documented.
local TweenService = game:GetService("TweenService")
for _, style in { Enum.EasingStyle.Bezier, Enum.EasingStyle.Spring } do
    local ok = pcall(function()
        return TweenService:GetValue(0.5, style, Enum.EasingDirection.In)
    end)
    log("GetValue", style.Name, "ok", ok)
    local created = pcall(function()
        return TweenInfo.new(1, style)
    end)
    log("TweenInfo.new", style.Name, "ok", created)
end
local linear = TweenInfo.new(1, Enum.EasingStyle.Linear)
log("Linear", linear.EasingStyle, TweenService:GetValue(0.5, Enum.EasingStyle.Linear, Enum.EasingDirection.In))
