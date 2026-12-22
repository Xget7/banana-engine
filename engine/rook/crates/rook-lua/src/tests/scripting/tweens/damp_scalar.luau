local function fmt(x) return tostring(math.round(x*1000)) end
local function check(k,f) local ok,v=pcall(f) log(k,ok and tostring(v) or "error") end
check("fixture",function()
local t=game:GetService("TweenService")
for i,s in {0,0.1,0.5,2} do
 for j,m in {0,2,1000} do
  for k,d in {0,1/60,0.1,1} do
   check("s"..i..j..k,function()
    local x,v=t:SmoothDamp(0,10,0,s,m,d)
    return fmt(x)..","..fmt(v)
   end)
  end
 end
end
return "done" end)
