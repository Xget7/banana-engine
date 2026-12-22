local function fmt(x) local n=math.round(x*1000) return n==0 and "0" or tostring(n) end
local function vec(v) return fmt(v.X)..","..fmt(v.Y)..","..fmt(v.Z) end
local function check(k,f) local ok,v=pcall(f) log(k,ok and tostring(v) or "error") end
check("fixture",function()
local t=game:GetService("TweenService")
for i,s in {0,0.5} do
 for j,d in {0,0.1,1} do
  check("vel"..i..j,function()
   local x,v=t:SmoothDamp(CFrame.identity,CFrame.Angles(0,1,0),CFrame.Angles(0.5,0,0),s,10,d)
   local r={} for _,n in {v:GetComponents()} do table.insert(r,fmt(n)) end return table.concat(r,",")
  end)
 end
end
return "done" end)
