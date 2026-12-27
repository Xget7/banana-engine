use super::scene;

const PRELUDE: &str = r#"
local service = game:GetService("PathfindingService")
local floorTop = 2000.25
local queryY = 2000.5
local function box(x, y, z, sx, sy, sz)
local p = Instance.new("Part")
p.Anchored = true
p.Size = Vector3.new(sx, sy, sz)
p.Position = Vector3.new(x, y, z)
p.Parent = workspace
return p
end
local function floor()
return box(160, floorTop - 0.5, 160, 60, 1, 60)
end
local function blocker(x, z, width)
return box(x, floorTop + 20, z, width, 40, width)
end
local function near(a, b)
return math.abs(a - b) <= 0.002
end
local function assert_point(wp, x, y, z)
local p = wp.Position
assert(near(p.X, x) and near(p.Y, y) and near(p.Z, z), tostring(p))
end
local function assert_walk(points)
for i, wp in ipairs(points) do
    assert(wp.Action == Enum.PathWaypointAction.Walk, i .. " action")
    assert(wp.Label == "Plastic", i .. " label")
end
end
local function assert_route(points, expected)
assert(#points == #expected, "count " .. #points)
for i, wp in ipairs(points) do
    local p = wp.Position
    local found = string.format("%.4f,%.4f,%.4f", p.X, p.Y, p.Z)
    assert(found == expected[i], i .. " position " .. found)
    assert(wp.Action == Enum.PathWaypointAction.Walk, i .. " action")
end
end
local function box_distance(p, x0, x1, z0, z1)
local dx = math.max(x0 - p.X, 0, p.X - x1)
local dz = math.max(z0 - p.Z, 0, p.Z - z1)
return math.sqrt(dx * dx + dz * dz)
end
local function assert_interior_clearance(points, x0, x1, z0, z1, radius)
for i = 2, #points - 1 do
    local d = box_distance(points[i].Position, x0, x1, z0, z1)
    assert(d >= radius - 0.002, i .. " clearance " .. tostring(d))
end
end
local function route(path, a, b)
path:ComputeAsync(a, b)
assert(path.Status == Enum.PathStatus.Success, tostring(path.Status))
return path:GetWaypoints()
end
local function no_path(path, a, b)
path:ComputeAsync(a, b)
assert(path.Status == Enum.PathStatus.NoPath, tostring(path.Status))
assert(#path:GetWaypoints() == 0)
end
"#;

#[test]
fn horizontal_exits_preserve_waypoint_spacing_for_tall_and_wide_blocks() {
    scene(
        PRELUDE,
        r#"
    floor()
    local p = service:CreatePath({AgentRadius = 2})
    for _, width in ipairs({8, 16}) do
        local wall = box(160, floorTop + 4, 160, width, 8, width)
        local edge = 160 - width / 2
        local inside = Vector3.new(edge + 1, queryY, 160.5)
        local outside = Vector3.new(140, queryY, 160.5)
        for _, reverse in ipairs({false, true}) do
            local points = route(p, reverse and outside or inside, reverse and inside or outside)
            assert(#points == (edge - 140) / 4 + 1)
            assert_walk(points)
            for i, wp in ipairs(points) do
                local dx = 4 * (i - 1)
                assert_point(wp, reverse and 140 + dx or edge - dx, 2001, 160.5)
            end
        end
        wall:Destroy()
    end
"#,
        160,
    );
}

#[test]
fn blocked_endpoint_projects_to_nearest_raw_face() {
    scene(
        PRELUDE,
        r#"
    floor()
    blocker(151, 160, 8)
    local a, b = Vector3.new(150, queryY, 160), Vector3.new(170, queryY, 160)
    local p = service:CreatePath({AgentRadius = 2})
    local points = route(p, a, b)
    assert_walk(points)
    assert_point(points[1], 147, 2001, 160)
    assert_point(points[#points], 170, 2001, 160)
    assert_route(points, {
        "147.0000,2001.0000,160.0000", "145.8279,2001.0000,163.8244", "145.2322,2001.0000,165.7678",
        "149.2224,2001.0000,166.0489", "153.2125,2001.0000,166.3300", "155.3248,2001.0000,166.4788",
        "158.9841,2001.0000,164.8633", "162.6433,2001.0000,163.2478", "166.3026,2001.0000,161.6323",
        "169.9619,2001.0000,160.0168", "170.0000,2001.0000,160.0000",
    })
"#,
        120,
    );
}

#[test]
fn both_blocked_endpoints_project_and_detour_outside_the_solid() {
    scene(
        PRELUDE,
        r#"
    floor()
    blocker(160, 160, 16)
    local a, b = Vector3.new(154, queryY, 161), Vector3.new(166, queryY, 159)
    local p = service:CreatePath({AgentRadius = 2})
    local points = route(p, a, b)
    assert_walk(points)
    assert(#points == 12, "count " .. #points)
    assert_point(points[1], 152, 2001, 161)
    assert_point(points[#points], 168, 2001, 159)
    for i = 2, #points - 1 do
        local d = box_distance(points[i].Position, 152, 168, 152, 168)
        assert(d >= 0.2, i .. " clearance " .. tostring(d))
    end
"#,
        120,
    );
}

#[test]
fn coincident_projected_endpoints_are_no_path() {
    scene(
        PRELUDE,
        r#"
    floor()
    blocker(160, 160, 16)
    local a, b = Vector3.new(154, queryY, 161), Vector3.new(155, queryY, 161)
    local p = service:CreatePath({AgentRadius = 2})
    no_path(p, a, b)
"#,
        120,
    );
}

#[test]
fn same_face_projection_keeps_the_face_segment() {
    scene(
        PRELUDE,
        r#"
    floor()
    blocker(160, 160, 16)
    local a, b = Vector3.new(154, queryY, 162), Vector3.new(154, queryY, 158)
    local p = service:CreatePath({AgentRadius = 2})
    local points = route(p, a, b)
    assert_walk(points)
    assert(#points == 2)
    assert_point(points[1], 152, 2001, 162)
    assert_point(points[2], 152, 2001, 158)
"#,
        120,
    );
}

#[test]
fn projected_endpoint_radius_keeps_projection_and_clears_the_solid() {
    scene(
        PRELUDE,
        r#"
    floor()
    blocker(160, 160, 16)
    local a, b = Vector3.new(154, queryY, 161), Vector3.new(166, queryY, 159)
    for _, radius in ipairs({1, 2, 4}) do
        local p = service:CreatePath({AgentRadius = radius})
        local points = route(p, a, b)
        assert_walk(points)
        assert(#points >= 8, radius .. " count " .. #points)
        assert_point(points[1], 152, 2001, 161)
        assert_point(points[#points], 168, 2001, 159)
        for i = 2, #points - 1 do
            local d = box_distance(points[i].Position, 152, 168, 152, 168)
            assert(d >= 0.1, radius .. " " .. i .. " clearance " .. tostring(d))
        end
    end
"#,
        160,
    );
}

#[test]
fn outside_endpoint_is_not_projected() {
    scene(
        PRELUDE,
        r#"
    floor()
    blocker(151, 160, 8)
    local a, b = Vector3.new(140, queryY, 160), Vector3.new(170, queryY, 160)
    local p = service:CreatePath({AgentRadius = 2})
    local points = route(p, a, b)
    assert_walk(points)
    assert_point(points[1], 140, 2001, 160)
    assert_point(points[#points], 170, 2001, 160)
    assert_interior_clearance(points, 147, 155, 156, 164, 2)
"#,
        120,
    );
}

#[test]
fn tied_endpoint_projects_to_a_nearest_raw_face() {
    scene(
        PRELUDE,
        r#"
    floor()
    blocker(160, 160, 16)
    local a, b = Vector3.new(160, queryY, 160), Vector3.new(180, queryY, 161)
    local p = service:CreatePath({AgentRadius = 2})
    local points = route(p, a, b)
    assert_walk(points)
    local first = points[1].Position
    local on_face = (near(first.X, 152) or near(first.X, 168)) and first.Z >= 152 and first.Z <= 168
        or (near(first.Z, 152) or near(first.Z, 168)) and first.X >= 152 and first.X <= 168
    assert(on_face and first.Y == 2001, tostring(first))
    assert_point(points[#points], 180, 2001, 161)
"#,
        120,
    );
}

#[test]
fn raised_endpoint_traverses_supported_tops_with_asymmetric_height_limit() {
    scene(
        PRELUDE,
        r#"
    floor()
    local p = service:CreatePath({AgentRadius = 2})
    local cases = {
        {8, 1, true}, {8, 2, true}, {8, 4, true}, {8, 6, true},
        {8, 7, false}, {16, 7, false}, {4, 6, true}, {4, 7, false},
        {4, 7.25, false}, {8, 7.25, false}, {8, 7.5, false},
        {8, 7.75, false}, {16, 7.25, false}, {16, 7.75, false},
    }
    local function has_jump(points)
        for _, wp in ipairs(points) do
            if wp.Action == Enum.PathWaypointAction.Jump then return true end
        end
        return false
    end
    local function check_route(points, top, low)
        if low then
            assert_walk(points)
            for _, wp in ipairs(points) do assert_point(wp, wp.Position.X, 2001, wp.Position.Z) end
        else
            assert(has_jump(points))
            for _, wp in ipairs(points) do
                assert(wp.Label == "Jump" or wp.Label == "Plastic")
            end
            assert(points[1].Position.Y == 2001 or points[1].Position.Y == top)
            assert(points[#points].Position.Y == 2001 or points[#points].Position.Y == top)
        end
    end
    for _, item in ipairs(cases) do
        local width, height, ingress = item[1], item[2], item[3]
        local top = math.ceil(floorTop + height)
        local low = height < 2
        local wall = box(160, floorTop + height / 2, 160, width, height, width)
        local inside = Vector3.new(160 - width / 2 + 1, queryY, 160.5)
        local outside = Vector3.new(140, queryY, 160.5)
        local out = route(p, inside, outside)
        check_route(out, top, low)
        if low then
            assert_point(out[1], inside.X, 2001, 160.5)
        else
            assert_point(out[1], inside.X, top, 160.5)
            assert_point(out[#out], 140, 2001, 160.5)
        end
        if ingress then
            local back = route(p, outside, inside)
            check_route(back, top, low)
            if low then
                assert_point(back[#back], inside.X, 2001, 160.5)
            else
                assert_point(back[1], 140, 2001, 160.5)
                assert_point(back[#back], inside.X, top, 160.5)
            end
        else
            no_path(p, outside, inside)
        end
        wall:Destroy()
    end
"#,
        280,
    );
}

#[test]
fn raised_endpoint_projection_follows_the_rounded_query_height() {
    scene(
        PRELUDE,
        r#"
    floor()
    local p = service:CreatePath({AgentRadius = 2})
    local wall = box(160, floorTop + 4, 160, 8, 8, 8)
    local low = Vector3.new(157, queryY, 160.5)
    local out_low = Vector3.new(140, queryY, 160.5)
    local side = route(p, low, out_low)
    assert_walk(side)
    assert_point(side[1], 156, 2001, 160.5)
    local reverse_side = route(p, out_low, low)
    assert_walk(reverse_side)
    assert_point(reverse_side[#reverse_side], 156, 2001, 160.5)
    local high_y = floorTop + 2
    local high = Vector3.new(157, high_y, 160.5)
    local out_high = Vector3.new(140, high_y, 160.5)
    local top = route(p, high, out_high)
    assert_point(top[1], 157, 2009, 160.5)
    assert_point(top[#top], 140, 2001, 160.5)
    assert(top[1].Action == Enum.PathWaypointAction.Walk)
    local jumped = false
    for _, wp in ipairs(top) do
        if wp.Action == Enum.PathWaypointAction.Jump then jumped = true end
    end
    assert(jumped)
    no_path(p, out_high, high)
"#,
        180,
    );
    scene(
        PRELUDE,
        r#"
    local top = 2000
    box(160, top - 0.5, 160, 60, 1, 60)
    local p = service:CreatePath({AgentRadius = 2})
    local wall = box(160, top + 4, 160, 8, 8, 8)
    local inside = Vector3.new(157, top + 0.25, 160.5)
    local outside = Vector3.new(140, top + 0.25, 160.5)
    local points = route(p, inside, outside)
    assert_point(points[1], 157, 2008, 160.5)
    assert_point(points[#points], 140, 2000, 160.5)
    no_path(p, outside, inside)
    wall.Size = Vector3.new(8, 7.75, 8)
    wall.Position = Vector3.new(160, top + 3.875, 160)
    local lower = route(p, inside, outside)
    assert_point(lower[1], 157, 2008, 160.5)
    assert_point(lower[#lower], 140, 2000, 160.5)
    no_path(p, outside, inside)
"#,
        180,
    );
}

#[test]
fn raised_endpoint_respects_material_costs_and_blocked_landings() {
    scene(
        PRELUDE,
        r#"
    floor()
    local wall = box(160, floorTop + 2, 160, 8, 4, 8)
    local inside = Vector3.new(157, queryY, 160.5)
    local outside = Vector3.new(140, queryY, 160.5)
    wall.Material = Enum.Material.Wood
    local closed = service:CreatePath({AgentRadius = 2, Costs = {Wood = math.huge}})
    local points = route(closed, inside, outside)
    assert_point(points[1], 156, 2001, 160.5)
    local pricey = service:CreatePath({AgentRadius = 2, Costs = {Wood = 100}})
    points = route(pricey, inside, outside)
    assert_point(points[1], 157, 2005, 160.5)
    assert(points[1].Action == Enum.PathWaypointAction.Walk and points[1].Label == "Wood")
    assert_point(points[#points], 140, 2001, 160.5)
    wall.Material = Enum.Material.Plastic
    local strip = box(145, floorTop - 0.25, 160, 4, 0.5, 60)
    strip.Material = Enum.Material.Wood
    local cut = service:CreatePath({AgentRadius = 2, Costs = {Wood = math.huge}})
    no_path(cut, inside, outside)
    strip:Destroy()
"#,
        180,
    );
    scene(
        PRELUDE,
        r#"
    floor()
    local block = box(160, floorTop + 2, 160, 8, 4, 8)
    box(152, floorTop + 12, 160, 2, 24, 8)
    box(168, floorTop + 12, 160, 2, 24, 8)
    box(160, floorTop + 12, 152, 16, 24, 2)
    box(160, floorTop + 12, 168, 16, 24, 2)
    local inside = Vector3.new(157, queryY, 160.5)
    local outside = Vector3.new(140, queryY, 160.5)
    local p = service:CreatePath({AgentRadius = 2})
    no_path(p, inside, outside)
    block:Destroy()
"#,
        180,
    );
}

#[test]
fn projected_endpoint_routes_cross_floor_gaps_only_with_jump() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    box(155, floorTop + 20, 155, 12, 40, 8)
    box(155, floorTop + 20, 173, 12, 40, 8)
    box(160, floorTop - 0.5, 153, 60, 1, 20)
    local second = box(160, floorTop - 0.5, 173, 60, 1, 20)
    local a, b = Vector3.new(149.5, queryY, 153), Vector3.new(149.5, queryY, 175)
    for _, gap in ipairs({0, 2, 4, 8}) do
        second.CFrame = CFrame.new(160, floorTop - 0.5, 173 + gap)
        task.wait(0.4)
        for _, jump in ipairs({true, false}) do
            local p = service:CreatePath({AgentRadius = 2, AgentCanJump = jump})
            for _, reverse in ipairs({false, true}) do
                local from, to = reverse and b or a, reverse and a or b
                local id = gap .. "-" .. tostring(jump) .. "-" .. tostring(reverse)
                if gap == 0 then
                    local points = route(p, from, to)
                    assert_point(points[1], 149, 2001, reverse and 175 or 153)
                    assert_point(points[#points], 149, 2001, reverse and 153 or 175)
                    for i, wp in ipairs(points) do
                        assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " " .. i)
                    end
                elseif jump and gap <= 4 then
                    local points = route(p, from, to)
                    assert(#points >= 4, id .. " count")
                    assert_point(points[1], 149, 2001, reverse and 175 or 153)
                    assert_point(points[#points], 149, 2001, reverse and 153 or 175)
                    local jumps, landing = 0, nil
                    for i, wp in ipairs(points) do
                        if wp.Action == Enum.PathWaypointAction.Jump then
                            assert(wp.Label == "Jump", id .. " jump label")
                            jumps = jumps + 1
                            landing = i
                        else
                            assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
                        end
                    end
                    assert(jumps == 1 and landing and landing > 1 and landing < #points, id .. " jumps " .. jumps)
                else
                    no_path(p, from, to)
                end
            end
        end
    end
"#,
        240,
    );
}

#[test]
fn overlapping_and_rotated_blockers_project_endpoints_outside_the_solid() {
    scene(
        PRELUDE,
        r#"
    floor()
    local first = blocker(151, 160, 8)
    local second = blocker(153, 160, 8)
    local p = service:CreatePath({AgentRadius = 2})
    local function check(fromX, fromZ, allowed)
        local from = Vector3.new(fromX, queryY, fromZ)
        local goal = Vector3.new(170, queryY, 160)
        for _, reverse in ipairs({false, true}) do
            p:ComputeAsync(reverse and goal or from, reverse and from or goal)
            assert(p.Status == Enum.PathStatus.Success, tostring(p.Status))
            local points = p:GetWaypoints()
            assert(#points >= 2, "count " .. #points)
            local projected = reverse and points[#points] or points[1]
            assert(near(projected.Position.X, 152) and near(projected.Position.Y, 2001), tostring(projected.Position))
            local on_face = false
            for _, z in ipairs(allowed) do
                if near(projected.Position.Z, z) then on_face = true end
            end
            assert(on_face, tostring(projected.Position))
            local endpoint = reverse and points[1] or points[#points]
            assert_point(endpoint, 170, 2001, 160)
            for i, wp in ipairs(points) do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", i .. " action")
                if i > 1 then
                    local d = (wp.Position - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= 4.002, i .. " spacing " .. d)
                end
            end
            local closest = math.huge
            for i = 2, #points - 1 do
                closest = math.min(closest, box_distance(points[i].Position, 147, 157, 156, 164))
            end
            local clearance = string.format("%.4f", closest)
            assert(clearance == (reverse and "0.7999" or "1.6723"), "clearance " .. clearance)
        end
    end
    check(152, 160, {156, 164})
    check(152, 159, {156})
    check(152, 161, {164})
    second:Destroy()
    local rotated = blocker(151, 160, 8)
    rotated.CFrame = CFrame.new(150, floorTop + 20, 160) * CFrame.Angles(0, math.pi / 4, 0)
    local from = Vector3.new(150, queryY, 160)
    local goal = Vector3.new(170, queryY, 160)
    assert_route(route(p, from, goal), {
        "147.0000,2001.0000,163.0000", "144.6903,2001.0000,164.9567", "147.5187,2001.0000,167.7851",
        "148.0433,2001.0000,168.3097", "151.3809,2001.0000,168.4708", "155.0218,2001.0000,166.8144",
        "158.6627,2001.0000,165.1580", "162.3036,2001.0000,163.5015", "165.9445,2001.0000,161.8451",
        "169.5854,2001.0000,160.1886", "170.0000,2001.0000,160.0000",
    })
    assert_route(route(p, goal, from), {
        "170.0000,2001.0000,160.0000", "166.3591,2001.0000,161.6564", "162.7182,2001.0000,163.3129",
        "159.0773,2001.0000,164.9693", "155.4364,2001.0000,166.6257", "151.7955,2001.0000,168.2822",
        "151.3809,2001.0000,168.4708", "148.0433,2001.0000,168.3097", "145.2149,2001.0000,165.4813",
        "144.6903,2001.0000,164.9567", "147.0000,2001.0000,163.0000",
    })
    rotated:Destroy()
    first:Destroy()
"#,
        160,
    );
}

#[test]
fn grounded_routes_keep_supported_free_edges_across_yaw_and_radius() {
    scene(
        PRELUDE,
        r#"
    local top = 2000
    local diagonal = {
        "160.0000,2000.0000,160.0000", "163.8313,2000.0000,161.1494", "167.6626,2000.0000,162.2988",
        "170.0000,2000.0000,163.0000",
    }
    local along = {
        "152.0000,2000.0000,163.0000", "168.0000,2000.0000,163.0000",
    }
    local edges = {
        [0] = {
            {edge = diagonal, past = diagonal, along = along},
            {edge = diagonal, past = diagonal, along = along},
        },
        [45] = {
            {
                edge = {
                    "160.0000,2000.0000,160.0000", "163.2028,2000.0000,157.6037", "166.4056,2000.0000,155.2075",
                    "168.6237,2000.0000,153.5480", "169.1924,2000.0000,155.0000",
                },
                past = {
                    "160.0000,2000.0000,160.0000", "163.2028,2000.0000,157.6037", "166.4056,2000.0000,155.2075",
                    "168.6237,2000.0000,153.5480", "169.2631,2000.0000,155.0000",
                },
                along = {
                    "156.5352,2000.0000,167.8489", "155.7997,2000.0000,166.1004", "158.6281,2000.0000,163.2719",
                    "161.4566,2000.0000,160.4435", "164.2850,2000.0000,157.6151", "166.1004,2000.0000,155.7997",
                    "167.8489,2000.0000,156.5352",
                },
            },
            {
                edge = {
                    "160.0000,2000.0000,160.0000", "162.9936,2000.0000,157.3470", "165.9872,2000.0000,154.6941",
                    "168.3729,2000.0000,152.5799", "169.1924,2000.0000,155.0000",
                },
                past = {
                    "160.0000,2000.0000,160.0000", "162.9936,2000.0000,157.3470", "165.9872,2000.0000,154.6941",
                    "168.3729,2000.0000,152.5799", "169.2631,2000.0000,155.0000",
                },
                along = {
                    "156.5352,2000.0000,167.8489", "154.9995,2000.0000,165.5006", "157.8280,2000.0000,162.6722",
                    "160.6564,2000.0000,159.8438", "163.4848,2000.0000,157.0153", "165.5006,2000.0000,154.9995",
                    "167.8489,2000.0000,156.5352",
                },
            },
        },
    }
    for _, yaw in ipairs({0, 45}) do
        local ground = box(160, top - 0.5, 160, 40, 1, 6)
        ground.CFrame = CFrame.new(160, top - 0.5, 160) * CFrame.Angles(0, math.rad(yaw), 0)
        local cf = ground.CFrame * CFrame.new(0, 0.5, 0)
        local function at(x, z)
            return cf * Vector3.new(x, 0, z)
        end
        local function local_point(wp)
            local p = cf:PointToObjectSpace(wp.Position)
            return p.X, p.Z
        end
        for _, radius in ipairs({1, 2}) do
            local p = service:CreatePath({AgentRadius = radius, AgentCanJump = false, WaypointSpacing = 4})
            local id = yaw .. "-" .. radius
            local points = route(p, at(0, 0), at(10, 2.1))
            assert(#points >= 2)
            local sx, sz = local_point(points[1])
            local ex, ez = local_point(points[#points])
            assert(near(sx, 0) and near(sz, 0), id .. " start")
            assert(near(ex, 10) and near(ez, 2.1), id .. " goal " .. tostring(ex) .. "," .. tostring(ez))
            for i = 2, #points do
                local d = (points[i].Position - points[i - 1].Position).Magnitude
                assert(d > 0 and d <= 4.001, id .. " spacing " .. d)
            end
            points = route(p, at(-8, 2.1), at(8, 2.1))
            if yaw == 0 then
                assert(#points == 5, id .. " count " .. #points)
            end
            for i = 1, 5 do
                local x, z = local_point(points[i])
                assert(near(x, -8 + 4 * (i - 1)) and near(z, 2.1), id .. " point " .. i)
            end
            ex, ez = local_point(points[#points])
            assert(near(ex, 8) and near(ez, 2.1), id .. " last " .. tostring(ex) .. "," .. tostring(ez))
            local recorded = edges[yaw][radius]
            assert_route(route(p, at(0, 0), at(10, 3.0)), recorded.edge)
            assert_route(route(p, at(0, 0), at(10, 3.1)), recorded.past)
            assert_route(route(p, at(-8, 3.1), at(8, 3.1)), recorded.along)
            p:Destroy()
        end
        ground:Destroy()
    end
"#,
        160,
    );
}

#[test]
fn grounded_routes_cross_small_gaps_and_narrow_floors_beside_walls() {
    scene(
        PRELUDE,
        r#"
    local ground = box(160, floorTop - 0.5, 160, 40, 1, 6)
    local wall = box(160, floorTop + 2, 163.5, 8, 4, 1)
    local p = service:CreatePath({AgentRadius = 2, AgentCanJump = false, WaypointSpacing = 4})
    local start = Vector3.new(152, queryY, 162.1)
    local goal = Vector3.new(168, queryY, 162.1)
    local points = route(p, start, goal)
    assert_route(points, {
        "152.0000,2001.0000,162.1000", "156.0000,2001.0000,162.1000", "160.0000,2001.0000,162.1000",
        "164.0000,2001.0000,162.1000", "168.0000,2001.0000,162.1000",
    })
    wall:Destroy()
    ground:Destroy()

    local left = box(152, floorTop - 0.5, 160, 16, 1, 6)
    local right = box(168.5, floorTop - 0.5, 160, 16, 1, 6)
    local gap = service:CreatePath({AgentRadius = 1, AgentCanJump = false, WaypointSpacing = 4})
    local forward = route(gap, Vector3.new(150, queryY, 160), Vector3.new(170, queryY, 160))
    assert(#forward == 6, "half-stud gap forward count " .. #forward)
    assert_walk(forward)
    for i, x in ipairs({150, 154, 158, 162, 166, 170}) do
        assert_point(forward[i], x, 2001, 160)
    end
    local reverse = route(gap, Vector3.new(170, queryY, 160), Vector3.new(150, queryY, 160))
    assert(#reverse == 6, "half-stud gap reverse count " .. #reverse)
    assert_walk(reverse)
    for i, x in ipairs({170, 166, 162, 158, 154, 150}) do
        assert_point(reverse[i], x, 2001, 160)
    end
    left:Destroy()
    right:Destroy()

    local function crossing(path, a, b, label)
        local points = route(path, a, b)
        assert_walk(points)
        assert(#points >= 2, label .. " count " .. #points)
        assert_point(points[1], a.X, 2001, a.Z)
        assert_point(points[#points], b.X, 2001, b.Z)
        for i = 2, #points do
            local d = (points[i].Position - points[i - 1].Position).Magnitude
            assert(d > 0 and d <= 4.001, label .. " spacing " .. d)
        end
    end
    local function rejected(path, a, b)
        no_path(path, a, b)
        no_path(path, b, a)
    end
    local function recorded(path, a, b, forward, reverse)
        assert_route(route(path, a, b), forward)
        assert_route(route(path, b, a), reverse)
    end
    local function x_pair(lip, width, z, far_depth)
        local first = box(lip - 8, floorTop - 0.5, z, 16, 1, 6)
        local second = box(lip + width + 8, floorTop - 0.5, z, 16, 1, far_depth or 6)
        return first, second, Vector3.new(lip - 8, queryY, z), Vector3.new(lip + width + 8, queryY, z)
    end
    local function z_pair(lip, width, x, far_width)
        local first = box(x, floorTop - 0.5, lip - 8, 6, 1, 16)
        local second = box(x, floorTop - 0.5, lip + width + 8, far_width or 6, 1, 16)
        return first, second, Vector3.new(x, queryY, lip - 8), Vector3.new(x, queryY, lip + width + 8)
    end

    local first, second, from, to
    first, second, from, to = x_pair(-32, 0.5, -40)
    crossing(gap, from, to, "signed x half gap")
    crossing(gap, to, from, "signed x half gap reverse")
    first:Destroy()
    second:Destroy()

    first, second, from, to = x_pair(-32.25, 1, -80)
    crossing(gap, from, to, "signed x fractional gap")
    crossing(gap, to, from, "signed x fractional gap reverse")
    first:Destroy()
    second:Destroy()

    first, second, from, to = x_pair(-32.75, 1.25, -120)
    crossing(gap, from, to, "signed x offset phase gap")
    crossing(gap, to, from, "signed x offset phase gap reverse")
    first:Destroy()
    second:Destroy()

    first, second, from, to = z_pair(-32.25, 1, 200)
    crossing(gap, from, to, "signed z fractional gap")
    crossing(gap, to, from, "signed z fractional gap reverse")
    first:Destroy()
    second:Destroy()

    first, second, from, to = z_pair(0, 0.5, 240)
    crossing(gap, from, to, "z half gap")
    crossing(gap, to, from, "z half gap reverse")
    first:Destroy()
    second:Destroy()

    first, second, from, to = x_pair(0, 1, 320)
    rejected(gap, from, to)
    first:Destroy()
    second:Destroy()

    first, second, from, to = x_pair(0.5, 1.5, 360)
    rejected(gap, from, to)
    first:Destroy()
    second:Destroy()

    first, second, from, to = x_pair(-32.25, 1.25, -400)
    rejected(gap, from, to)
    first:Destroy()
    second:Destroy()

    first, second, from, to = z_pair(-32, 1, 280)
    rejected(gap, from, to)
    first:Destroy()
    second:Destroy()

    first, second, from, to = x_pair(0, 0.5, 440, 4)
    recorded(gap, from, to, {
        "-8.0000,2001.0000,440.0000", "-4.0000,2001.0000,440.0000", "0.0000,2001.0000,440.0000",
        "4.0000,2001.0000,440.0000", "8.0000,2001.0000,440.0000", "8.5000,2001.0000,440.0000",
    }, {
        "8.5000,2001.0000,440.0000", "4.5000,2001.0000,440.0000", "0.5000,2001.0000,440.0000",
        "-3.5000,2001.0000,440.0000", "-7.5000,2001.0000,440.0000", "-8.0000,2001.0000,440.0000",
    })
    first:Destroy()
    second:Destroy()

    first, second, from, to = z_pair(0, 0.5, 480, 4)
    recorded(gap, from, to, {
        "480.0000,2001.0000,-8.0000", "480.0000,2001.0000,-4.0000", "480.0000,2001.0000,0.0000",
        "480.0000,2001.0000,4.0000", "480.0000,2001.0000,8.0000", "480.0000,2001.0000,8.5000",
    }, {
        "480.0000,2001.0000,8.5000", "480.0000,2001.0000,4.5000", "480.0000,2001.0000,0.5000",
        "480.0000,2001.0000,-3.5000", "480.0000,2001.0000,-7.5000", "480.0000,2001.0000,-8.0000",
    })
    first:Destroy()
    second:Destroy()

    first = box(-8, floorTop - 0.5, 520, 16, 1, 6)
    second = box(8.5, floorTop - 0.5, 520.5, 16, 1, 6)
    recorded(gap, Vector3.new(-8, queryY, 520), Vector3.new(8.5, queryY, 520.5), {
        "-8.0000,2001.0000,520.0000", "-4.0018,2001.0000,520.1212", "-0.0037,2001.0000,520.2423",
        "3.9945,2001.0000,520.3635", "7.9927,2001.0000,520.4846", "8.5000,2001.0000,520.5000",
    }, {
        "8.5000,2001.0000,520.5000", "4.5018,2001.0000,520.3788", "0.5037,2001.0000,520.2577",
        "-3.4945,2001.0000,520.1365", "-7.4927,2001.0000,520.0154", "-8.0000,2001.0000,520.0000",
    })
    first:Destroy()
    second:Destroy()

    local rotated = CFrame.new(160, floorTop - 0.5, 160) * CFrame.Angles(0, math.rad(45), 0)
    first = box(160, floorTop - 0.5, 160, 20, 1, 6)
    first.CFrame = rotated * CFrame.new(-10, 0, 0)
    second = box(160, floorTop - 0.5, 160, 20, 1, 6)
    second.CFrame = rotated * CFrame.new(10.5, 0, 0)
    local rotated_top = rotated * CFrame.new(0, 0.5, 0)
    from, to = rotated_top * Vector3.new(-10, 0.25, 0), rotated_top * Vector3.new(10.5, 0.25, 0)
    recorded(gap, from, to, {
        "152.9289,2001.0000,167.0711", "155.7574,2001.0000,164.2426", "158.5858,2001.0000,161.4142",
        "161.4142,2001.0000,158.5858", "164.2426,2001.0000,155.7574", "167.0711,2001.0000,152.9289",
        "167.4246,2001.0000,152.5754",
    }, {
        "167.4246,2001.0000,152.5754", "164.5962,2001.0000,155.4038", "161.7678,2001.0000,158.2322",
        "158.9393,2001.0000,161.0607", "156.1109,2001.0000,163.8891", "153.2825,2001.0000,166.7175",
        "152.9289,2001.0000,167.0711",
    })
    first:Destroy()
    second:Destroy()

    local narrow = box(160, floorTop - 0.5, 160, 40, 1, 1.9)
    local thin = service:CreatePath({AgentRadius = 1, AgentCanJump = false, WaypointSpacing = 4})
    from, to = Vector3.new(155, queryY, 160), Vector3.new(165, queryY, 160)
    local narrow_forward = {
        "155.0000,2001.0000,160.0000", "159.0000,2001.0000,160.0000", "163.0000,2001.0000,160.0000",
        "165.0000,2001.0000,160.0000",
    }
    local narrow_reverse = {
        "165.0000,2001.0000,160.0000", "161.0000,2001.0000,160.0000", "157.0000,2001.0000,160.0000",
        "155.0000,2001.0000,160.0000",
    }
    recorded(thin, from, to, narrow_forward, narrow_reverse)
    narrow.Size = Vector3.new(40, 1, 3)
    local tight = service:CreatePath({AgentRadius = 2, AgentCanJump = false, WaypointSpacing = 4})
    recorded(tight, from, to, narrow_forward, narrow_reverse)
    narrow:Destroy()
"#,
        180,
    );
}
