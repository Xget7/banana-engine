local ORIGIN = Vector3.new(1000, 0, 1000)
local SIZES = { 8, 16 }
local PER_PART_HEAP_KB = 0.5

local function heapKb()
  collectgarbage("collect")
  collectgarbage("collect")
  return collectgarbage("count")
end

local function build(edge)
  local model = Instance.new("Model")
  model.Name = "ScalingWorld"
  local parts = table.create(edge * edge)
  local index = 0
  for x = 0, edge - 1 do
    for z = 0, edge - 1 do
      index += 1
      local part = Instance.new("Part")
      part.Name = "Cell"
      part.Anchored = true
      part.Size = Vector3.new(1, 1, 1)
      part.CFrame = CFrame.new(ORIGIN + Vector3.new(x * 2, 0, z * 2))
      part.Parent = model
      parts[index] = part
    end
  end
  model.Parent = workspace
  return model, parts
end

local function expectCount(name, actual, expected)
  if actual ~= expected then
    error(string.format("%s expected %d, got %d", name, expected, actual), 0)
  end
end

local function expectBudget(name, value, budget)
  if value < 0 or value > budget then
    error(string.format("%s %.3f outside 0..%.3f", name, value, budget), 0)
  end
end

local function measure(edge)
  local baseline = heapKb()
  local model, parts = build(edge)
  local heap = heapKb() - baseline
  local hits = 0
  for _, part in parts do
    local hit = workspace:Raycast(part.Position + Vector3.new(0, 5, 0), Vector3.new(0, -10, 0))
    if hit and hit.Instance == part then
      hits += 1
    end
  end
  local center = ORIGIN + Vector3.new(edge - 1, 0, edge - 1)
  local box =
    #workspace:GetPartBoundsInBox(CFrame.new(center), Vector3.new(edge * 2 + 1, 3, edge * 2 + 1))
  local near = #workspace:GetPartBoundsInRadius(center, edge)
  local expectedNear = 0
  local half = Vector3.new(0.5, 0.5, 0.5)
  for _, part in parts do
    local offset = part.Position - center
    local outside = Vector3.new(
      math.max(math.abs(offset.X) - half.X, 0),
      math.max(math.abs(offset.Y) - half.Y, 0),
      math.max(math.abs(offset.Z) - half.Z, 0)
    )
    if outside.Magnitude <= edge + 1e-3 then
      expectedNear += 1
    end
  end
  local result = {
    edge = edge,
    parts = #parts,
    heap = heap,
    perPart = heap / #parts,
    hits = hits,
    box = box,
    near = near,
    expectedNear = expectedNear,
  }
  model:Destroy()
  return result
end

local results = {}
for _, edge in SIZES do
  results[#results + 1] = measure(edge)
end

local report = {}
for _, r in results do
  report[#report + 1] = string.format(
    "edge=%d parts=%d heap_kb=%.2f per_part_kb=%.3f hits=%d box=%d near=%d expected_near=%d",
    r.edge,
    r.parts,
    r.heap,
    r.perPart,
    r.hits,
    r.box,
    r.near,
    r.expectedNear
  )
end

if SCALING_REPORT then
  error(table.concat(report, " | "), 0)
end

for _, r in results do
  expectCount("parts", r.parts, r.edge * r.edge)
  expectCount("raycast_hits", r.hits, r.parts)
  expectCount("box_parts", r.box, r.parts)
  expectCount("radius_parts", r.near, r.expectedNear)
  expectBudget("per_part_heap_kb", r.perPart, PER_PART_HEAP_KB)
end
expectCount("heap_grows", results[2].heap > results[1].heap and 1 or 0, 1)

assert(not pcall(expectCount, "control", 1, 2))
assert(not pcall(expectBudget, "control", 3, 2))

if SCALING_CONTROL then
  expectCount("control_raycast_hits", results[1].hits, results[1].parts + 1)
end

return true
