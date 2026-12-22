local function fmt(x) local n=math.round(x*1000) return n==0 and "0" or tostring(n) end
local function vec(v) return fmt(v.X)..","..fmt(v.Y)..","..fmt(v.Z) end
local function check(k,f) local ok,v=pcall(f) log(k,ok and tostring(v) or "error") end
check("fixture",function()
local t=game:GetService("TweenService")
for i,s in {0,0.5} do
 for j,d in {-0.1,0,0.1,1} do
  for k,m in {2,1000} do
   check("scalar"..i..j..k,function()local x,v=t:SmoothDamp(1,8,2,s,m,d) return fmt(x)..","..fmt(v) end)
   check("cf"..i..j..k,function()
    local x,v=t:SmoothDamp(CFrame.identity,CFrame.new(3,4,0)*CFrame.Angles(0,1.2,0),CFrame.identity,s,m,d)
    return vec(x.Position).."/"..vec(x.LookVector).."/"..vec(v.Position).."/"..vec(v.LookVector)
   end)
  end
 end
end
return "done" end)
