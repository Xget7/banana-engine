local tween = game:GetService("TweenService")
local target = CFrame.new(6, -3, 9) * CFrame.Angles(0, math.pi / 3, 0)
local value = CFrame.identity
local velocity = CFrame.identity
local previous = (target.Position - value.Position).Magnitude
for _ = 1, 120 do
  value, velocity = tween:SmoothDamp(value, target, velocity, 0.25, nil, 1 / 60)
  local distance = (target.Position - value.Position).Magnitude
  assert(distance <= previous + 1e-5)
  assert(math.abs(value.LookVector:Dot(value.UpVector)) < 1e-4)
  previous = distance
end
assert(previous < 0.001)
assert(value.LookVector:Dot(target.LookVector) > 0.9999)
local position, rate = tween:SmoothDamp(0, 1, 0, 1, nil, 0.5)
assert(math.abs(position - 0.263352) < 1e-5)
assert(math.abs(rate - 0.736648) < 1e-5)
-- maxSpeed 0 caps only the seek; initial velocity still moves the value
-- and decays to 0. Independent control: 2 + 0.5 * 0.368324125 = 2.184162.
local paused, stopped = tween:SmoothDamp(2, 8, 1, 1, 0, 0.5)
assert(math.abs(paused - 2.184162) < 1e-5 and math.abs(stopped) < 1e-9)
for _, dt in { -1, 0 } do
  local unchanged, initialRate = tween:SmoothDamp(1, 3, 2, 0.5, nil, dt)
  assert(unchanged == 1 and initialRate == 2)
end
for _, bad in { 0 / 0, math.huge } do
  local nextPosition, nextRate = tween:SmoothDamp(0, 1, 0, 1, nil, bad)
  assert(nextPosition ~= nextPosition and nextRate ~= nextRate)
end
return true
