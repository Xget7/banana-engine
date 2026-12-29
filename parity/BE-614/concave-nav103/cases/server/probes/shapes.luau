local assets = game:GetService("AssetService")
local V = Vector3.new
local owned = {}

local function L(w, h, a, b)
	return { { 0, 0 }, { w, 0 }, { w, b }, { a, b }, { a, h }, { 0, h } }
end
local function U(w, h, t, f)
	return { { 0, 0 }, { w, 0 }, { w, h }, { w - t, h }, { w - t, f }, { t, f }, { t, h }, { 0, h } }
end
local function T(w, h, s, c)
	local l = (w - s) / 2
	return { { l, 0 }, { l + s, 0 }, { l + s, h - c }, { w, h - c }, { w, h }, { 0, h }, { 0, h - c }, { l, h - c } }
end
local function plus(w, s)
	local l, r = (w - s) / 2, (w + s) / 2
	return { { l, 0 }, { r, 0 }, { r, l }, { w, l }, { w, r }, { r, r }, { r, w }, { l, w }, { l, r }, { 0, r }, { 0, l }, { l, l } }
end
local function turn(outline, degrees)
	local c, s = math.cos(math.rad(degrees)), math.sin(math.rad(degrees))
	local out = {}
	for i, p in outline do
		out[i] = { math.round((c * p[1] - s * p[2]) * 4096) / 4096, math.round((s * p[1] + c * p[2]) * 4096) / 4096 }
	end
	return out
end

local shapes = {
	{ "l-eighth", L(6, 6, 0.75, 0.75), 2 },
	{ "l-three-eighths", L(12, 12, 4.5, 4.5), 2 },
	{ "l-uneven", L(16, 16, 2, 4), 2 },
	{ "l-wide", L(10, 5, 1.25, 1.25), 3 },
	{ "l-thin", L(20, 20, 0.625, 0.625), 1 },
	{ "l-deep", L(8, 8, 1, 1), 10 },
	{ "l-quarter-turn", turn(L(12, 8, 1.5, 1), 90), 2 },
	{ "l-thirty", turn(L(8, 8, 2, 2), 30), 2 },
	{ "u-thin", U(8, 8, 1, 1), 2 },
	{ "u-thick", U(12, 6, 3, 1.5), 2 },
	{ "u-wide", U(16, 4, 2, 1), 3 },
	{ "u-half-turn", turn(U(10, 7, 1.25, 1.75), 180), 2 },
	{ "t-even", T(8, 8, 2, 2), 2 },
	{ "t-thin", T(12, 9, 1.5, 1.125), 2 },
	{ "t-side", turn(T(10, 6, 2.5, 1.5), 90), 4 },
	{ "plus-small", plus(8, 2), 2 },
	{ "plus-thin", plus(12, 1.5), 2 },
	{ "stairs-four", { { 0, 0 }, { 8, 0 }, { 8, 2 }, { 6, 2 }, { 6, 4 }, { 4, 4 }, { 4, 6 }, { 2, 6 }, { 2, 8 }, { 0, 8 } }, 2 },
	{ "stairs-three", { { 0, 0 }, { 12, 0 }, { 12, 1.5 }, { 7, 1.5 }, { 7, 4 }, { 2.5, 4 }, { 2.5, 9 }, { 0, 9 } }, 2 },
	{ "notch-l", { { 0, 0 }, { 12, 0 }, { 12, 3 }, { 9, 3 }, { 9, 1.5 }, { 7.5, 1.5 }, { 7.5, 3 }, { 3, 3 }, { 3, 12 }, { 0, 12 } }, 2 },
	{ "notch-u", { { 0, 0 }, { 10, 0 }, { 10, 8 }, { 8.75, 8 }, { 8.75, 1.25 }, { 6, 1.25 }, { 6, 2.5 }, { 4, 2.5 }, { 4, 1.25 }, { 1.25, 1.25 }, { 1.25, 8 }, { 0, 8 } }, 2 },
	{ "comb", { { 0, 0 }, { 14, 0 }, { 14, 6 }, { 12, 6 }, { 12, 1.75 }, { 8, 1.75 }, { 8, 6 }, { 6, 6 }, { 6, 1.75 }, { 2, 1.75 }, { 2, 6 }, { 0, 6 } }, 2 },
}

local function area(a, b, c)
	return (b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1])
end
local function ears(p)
	local left, out = {}, {}
	for i = 1, #p do
		left[i] = i
	end
	while #left > 3 do
		local found = false
		for k = 1, #left do
			local i, j, m = left[(k - 2) % #left + 1], left[k], left[k % #left + 1]
			local a, b, c = p[i], p[j], p[m]
			local ear = area(a, b, c) > 1e-6
			if ear then
				for _, n in left do
					if n ~= i and n ~= j and n ~= m and area(a, b, p[n]) >= -1e-9 and area(b, c, p[n]) >= -1e-9 and area(c, a, p[n]) >= -1e-9 then
						ear = false
						break
					end
				end
			end
			if ear then
				out[#out + 1] = { i, j, m }
				table.remove(left, k)
				found = true
				break
			end
		end
		assert(found, "no ear")
	end
	out[#out + 1] = { left[1], left[2], left[3] }
	return out
end

local COUNT = 120
local ok, err = pcall(function()
	for n, shape in shapes do
		local name, outline, depth = shape[1], shape[2], shape[3]
		local mesh = assets:CreateEditableMesh()
		local front, back = {}, {}
		local lx, ly, hx, hy = math.huge, math.huge, -math.huge, -math.huge
		for i, p in outline do
			front[i] = mesh:AddVertex(V(p[1], p[2], depth))
			back[i] = mesh:AddVertex(V(p[1], p[2], 0))
			lx, ly, hx, hy = math.min(lx, p[1]), math.min(ly, p[2]), math.max(hx, p[1]), math.max(hy, p[2])
		end
		for _, t in ears(outline) do
			mesh:AddTriangle(front[t[1]], front[t[2]], front[t[3]])
			mesh:AddTriangle(back[t[1]], back[t[3]], back[t[2]])
		end
		for i = 1, #outline do
			local j = i % #outline + 1
			mesh:AddTriangle(back[i], back[j], front[j])
			mesh:AddTriangle(back[i], front[j], front[i])
		end
		local part = assets:CreateMeshPartAsync(Content.fromObject(mesh), { CollisionFidelity = Enum.CollisionFidelity.Default })
		mesh:Destroy()
		table.insert(owned, part)
		part.Anchored = true
		local at = V((n % 6) * 64, 300, math.floor(n / 6) * 48 + 900)
		part.CFrame = CFrame.new(at)
		part.Parent = workspace
		task.wait()
		local params = RaycastParams.new()
		params.FilterType = Enum.RaycastFilterType.Include
		params.FilterDescendantsInstances = { part }
		local size = part.Size
		log("BE-614 S", name, "size", string.format("%.3f %.3f %.3f", size.X, size.Y, size.Z), "bounds", lx, ly, hx, hy)
		for _, side in { "down", "up", "left", "right" } do
			local out = {}
			for i = 1, COUNT do
				local f = (i - 0.5) / COUNT
				local from, way, value
				if side == "down" then
					from, way = V(lx + f * (hx - lx), hy + 10, depth / 2), V(0, -(hy - ly) - 20, 0)
				elseif side == "up" then
					from, way = V(lx + f * (hx - lx), ly - 10, depth / 2), V(0, (hy - ly) + 20, 0)
				elseif side == "left" then
					from, way = V(lx - 10, ly + f * (hy - ly), depth / 2), V((hx - lx) + 20, 0, 0)
				else
					from, way = V(hx + 10, ly + f * (hy - ly), depth / 2), V(-(hx - lx) - 20, 0, 0)
				end
				local hit = workspace:Raycast(at + from, way, params)
				if hit then
					local p = hit.Position - at
					value = if side == "down" or side == "up" then p.Y else p.X
					out[i] = string.format("%.3f", value)
				else
					out[i] = "-"
				end
			end
			log("BE-614 S", name, side, ":", table.concat(out, " "))
		end
	end
end)
for _, p in owned do
	pcall(p.Destroy, p)
end
if not ok then
	log("ABORT", tostring(err))
end
log("done")
