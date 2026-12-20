local service = game:GetService("AssetService")
local mesh = service:CreateEditableMesh()
local a = mesh:AddVertex(Vector3.zero)
local b = mesh:AddVertex(Vector3.new(4, 0, 0))
local c = mesh:AddVertex(Vector3.new(0, 4, 0))
mesh:AddTriangle(a, b, c)
local copy = service:CreateEditableMeshAsync(Content.fromObject(mesh))
assert(copy.FixedSize and not pcall(function()
  copy:AddVertex(Vector3.one)
end), "fixed topology")
mesh:Destroy()
local face, point = copy:RaycastLocal(Vector3.new(1, 1, 2), Vector3.new(0, 0, -3))
assert(face and (point - Vector3.new(1, 1, 0)).Magnitude < 1e-5, "detached geometry")
copy:Destroy()
local size = Vector2.new(3, 2)
local image = service:CreateEditableImage({ Size = size })
local data = buffer.fromstring(string.char(17, 129, 255, 64, 12, 5, 80, 255))
image:WritePixelsBuffer(Vector2.new(1, 1), Vector2.new(2, 1), data)
local snapshot = service:CreateEditableImageAsync(Content.fromObject(image))
buffer.writeu8(data, 0, 0)
local bytes = image:ReadPixelsBuffer(Vector2.zero, size)
assert(buffer.len(bytes) == 24 and buffer.readu8(bytes, 16) == 17, "row stride or alias")
image:Destroy()
local pixels = snapshot:ReadPixelsBuffer(Vector2.zero, size)
assert(
  buffer.tostring(pixels)
    == string.rep(string.char(0), 16) .. string.char(17, 129, 255, 64, 12, 5, 80, 255),
  "snapshot RGBA"
)
assert(not pcall(function()
  snapshot:WritePixelsBuffer(Vector2.zero, size, buffer.create(1))
end), "short buffer")
assert(
  buffer.tostring(snapshot:ReadPixelsBuffer(Vector2.zero, size)) == buffer.tostring(pixels),
  "failed write changed pixels"
)
snapshot:Destroy()
return true
