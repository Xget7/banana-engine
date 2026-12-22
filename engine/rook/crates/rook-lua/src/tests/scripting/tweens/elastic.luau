local rs=game:GetService("RunService")
log("side",rs:IsServer(),rs:IsClient())
local ts=game:GetService("TweenService")
for i=0,128 do
 local t=i/128
 local function get(dir)
  return string.format("%.9f",ts:GetValue(t,Enum.EasingStyle.Elastic,dir))
 end
 log(i,get(Enum.EasingDirection.In),get(Enum.EasingDirection.Out),get(Enum.EasingDirection.InOut))
end
log("done")
