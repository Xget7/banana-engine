local path = Instance.new("Path2D")
local offset = UDim2.fromOffset
local point = Path2DControlPoint.new
path:SetControlPoints({
  point(offset(0, 0), offset(0, 0), offset(0, 120)),
  point(offset(120, 0), offset(0, 120), offset(0, 0)),
})
-- Integrating speed 360 * (1 - 2t + 2t^2) over [0, 1] gives 240 pixels.
assert(math.abs(path:GetLength() - 240) < 0.05, tostring(path:GetLength()))
local midpoint = offset(60, 90)
assert(path:GetPositionOnCurve(0.5) == midpoint, "cubic midpoint")
assert(
  path:GetPositionOnCurveArcLength(0.5) == midpoint,
  tostring(path:GetPositionOnCurveArcLength(0.5))
)
assert((path:GetTangentOnCurve(0.5) - Vector2.new(180, 0)).Magnitude < 0.001, "tangent")
assert(not pcall(function()
  path:GetPositionOnCurve("bad")
end), "invalid parameter")
path:InsertControlPoint(3, point(offset(120, -50)))
path.Closed = true
assert(math.abs(path:GetLength() - 420) < 0.05, "closing segment")
path.Closed = false
-- x(t) = 128t^3. One eighth of the distance is reached at t = 0.5.
path:SetControlPoints({
  point(offset(0, 0)),
  point(offset(128, 0), offset(-128, 0), offset(0, 0)),
})
assert(path:GetPositionOnCurve(0.5) == offset(16, 0), "parameter position")
assert(path:GetPositionOnCurveArcLength(0.125) == offset(16, 0), "arc position")
assert(path:GetTangentOnCurveArcLength(0.125) == Vector2.new(96, 0), "arc tangent")
path:Destroy()
return true
