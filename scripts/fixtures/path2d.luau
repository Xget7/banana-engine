local path = Instance.new("Path2D")
local frame = Instance.new("Frame")
path.Parent = frame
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
-- One handle is a quadratic section controlled by the handled endpoint:
-- C = P0 + RightTangent, so x(t) = 100t and y(t) = 100t(1 - t).
path:SetControlPoints({
  point(offset(0, 0), offset(0, 0), offset(50, 50)),
  point(offset(100, 0)),
})
assert(path:GetPositionOnCurve(0.5) == offset(50, 25), "quadratic midpoint")
assert(path:GetPositionOnCurve(0.25) == offset(25, 18), "quadratic quarter")
assert(
  (path:GetTangentOnCurve(0) - Vector2.new(100, 100)).Magnitude < 0.001,
  "quadratic start tangent"
)
assert(
  (path:GetTangentOnCurve(1) - Vector2.new(100, -100)).Magnitude < 0.001,
  "quadratic end tangent"
)
-- One incoming handle is also quadratic: x(t) = 128t^2.
-- One eighth of the distance is x = 16, at t = sqrt(1/8).
path:SetControlPoints({
  point(offset(0, 0)),
  point(offset(128, 0), offset(-128, 0), offset(0, 0)),
})
assert(path:GetPositionOnCurve(0.5) == offset(32, 0), "parameter position")
assert(math.abs(path:GetPositionOnCurveArcLength(0.125).X.Offset - 16) <= 1, "arc position")
assert(math.abs(path:GetTangentOnCurveArcLength(0.125).X - 90.51) < 0.01, "arc tangent")
path:Destroy()
frame:Destroy()
return true
