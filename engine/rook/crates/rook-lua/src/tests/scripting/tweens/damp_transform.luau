local function fmt(x) local n=math.round(x*1000) return n==0 and "0" or tostring(n) end
local function vec(v) return fmt(v.X)..","..fmt(v.Y)..","..fmt(v.Z) end
local function check(k,f) local ok,v=pcall(f) log(k,ok and tostring(v) or "error") end
check("fixture",function()
local t=game:GetService("TweenService")
for i,s in {0,0.4} do
 for j,d in {-0.1,0,0.05,0.5} do
  for k,m in {0,1,100} do
   check("cf"..i..j..k,function()
    local x,v=t:SmoothDamp(CFrame.new(1,2,3)*CFrame.Angles(0.3,0,0),CFrame.new(-2,6,7)*CFrame.Angles(0,1,0),CFrame.new(4,0,-2)*CFrame.Angles(0,0.4,0),s,m,d)
    local r={} for _,cf in {x,v} do for _,n in {cf:GetComponents()} do table.insert(r,fmt(n)) end end return table.concat(r,",")
   end)
  end
 end
end
return "done" end)
