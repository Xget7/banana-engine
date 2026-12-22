local function fmt(x) local n=math.round(x*1000) return n==0 and "0" or tostring(n) end
local function vec(v) return fmt(v.X)..","..fmt(v.Y)..","..fmt(v.Z) end
local function check(k,f) local ok,v=pcall(f) log(k,ok and tostring(v) or "error") end
check("fixture",function()
local t=game:GetService("TweenService")
for i,s in {0,0.25,1} do
 for j,d in {-0.1,0,0.05,0.5} do
  for k,m in {0,1} do
   check("s"..i..j..k,function()local x,v=t:SmoothDamp(1,5,3,s,m,d) return fmt(x)..","..fmt(v) end)
   check("v"..i..j..k,function()local x,v=t:SmoothDamp(Vector3.one,Vector3.new(-2,4,5),Vector3.new(3,-2,1),s,m,d) return vec(x).."/"..vec(v) end)
  end
 end
end
return "done" end)
