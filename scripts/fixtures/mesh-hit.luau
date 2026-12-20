local mesh = workspace.Mesh
local a = mesh:AddVertex(Vector3.zero)
local b = mesh:AddVertex(Vector3.new(4, 0, 0))
local c = mesh:AddVertex(Vector3.new(0, 4, 0))
local face = mesh:AddTriangle(a, b, c)
local origin = Vector3.new(1, 1, 2)
local direction = Vector3.new(0, 0, -3)
local function check(id, point, w, x, y, z)
  assert(id == face, "face ID")
  local ids = { [x] = true, [y] = true, [z] = true }
  assert(ids[a] and ids[b] and ids[c], "vertex IDs")
  assert((point - Vector3.new(1, 1, 0)).Magnitude < 1e-5, "hit point")
  assert(math.abs(w.X + w.Y + w.Z - 1) < 1e-5, "weights")
  local reconstructed = mesh:GetPosition(x) * w.X
    + mesh:GetPosition(y) * w.Y
    + mesh:GetPosition(z) * w.Z
  assert((reconstructed - point).Magnitude < 1e-5, "corner order")
end
check(mesh:FindClosestPointOnSurface(origin))
check(mesh:RaycastLocal(origin, direction))
assert(mesh:RaycastLocal(Vector3.new(3, 3, 2), direction) == nil, "ray miss")
mesh:Destroy()
return true
