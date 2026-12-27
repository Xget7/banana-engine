use super::scene;

const PRELUDE: &str = r#"
local service = game:GetService("PathfindingService")
local floorTop = 2000.25
local queryY = floorTop + 0.25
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
local function near(a, b)
return math.abs(a - b) <= 0.002
end
local function rect_distance(p, x0, x1, z0, z1)
local dx = math.max(x0 - p.X, 0, p.X - x1)
local dz = math.max(z0 - p.Z, 0, p.Z - z1)
return math.sqrt(dx * dx + dz * dz)
end
local function assert_waypoint(wp, x, y, z)
local p = wp.Position
assert(near(p.X, x) and near(p.Y, y) and near(p.Z, z), tostring(p))
end
local function no_path(path, a, b)
path:ComputeAsync(a, b)
assert(path.Status == Enum.PathStatus.NoPath, tostring(path.Status))
assert(#path:GetWaypoints() == 0)
end
"#;

#[test]
fn mixed_top_route_drops_from_the_shared_block_with_clearance() {
    scene(
        PRELUDE,
        r#"
    floor()
    local x0, x1, z0, z1 = 148, 172, 148, 172
    box(160, floorTop + 4, 160, 24, 8, 24)
    local startPoint = Vector3.new(160, queryY, 160)
    local finishPoint = Vector3.new(171, queryY, 160)
    for _, radius in ipairs({1, 2, 4}) do
        local path = service:CreatePath({AgentRadius = radius})
        path:ComputeAsync(startPoint, finishPoint)
        assert(path.Status == Enum.PathStatus.Success, "radius " .. radius)
        local points = path:GetWaypoints()
        assert(#points >= 4, "count " .. #points)
        assert_waypoint(points[1], 160, 2009, 160)
        assert_waypoint(points[#points], 172, 2001, 160)
        assert(points[1].Action == Enum.PathWaypointAction.Walk)
        assert(points[#points].Action == Enum.PathWaypointAction.Walk)
        local jumps = 0
        for i = 2, #points - 1 do
            local wp = points[i]
            local p = wp.Position
            assert(wp.Action == Enum.PathWaypointAction.Walk or wp.Action == Enum.PathWaypointAction.Jump)
            if wp.Action == Enum.PathWaypointAction.Jump then
                assert(wp.Label == "Jump")
                jumps = jumps + 1
            else
                assert(wp.Label == "Plastic", i .. " " .. wp.Label)
            end
            assert(near(p.Y, 2009) or near(p.Y, 2001), i .. " y=" .. p.Y)
            if near(p.Y, 2009) then
                assert(p.X >= x0 + 1 - 0.002 and p.X <= x1 - 1 + 0.002, i .. " top x=" .. p.X)
                assert(p.Z >= z0 + radius - 0.002 and p.Z <= z1 - radius + 0.002, i .. " top z=" .. p.Z)
            elseif wp.Action == Enum.PathWaypointAction.Jump then
                assert(rect_distance(p, x0, x1, z0, z1) >= radius - 0.002, i .. " landing clearance")
            else
                assert(rect_distance(p, x0, x1, z0, z1) >= 0.002, i .. " projected approach inside")
            end
            local a = points[i - 1].Position
            local b = p
            if i > 2 then
                local d = (b - a).Magnitude
                assert(d <= 4.002 or wp.Action == Enum.PathWaypointAction.Jump, i .. " spacing " .. d)
            end
        end
        assert(jumps == 1, "jumps " .. jumps)
        no_path(path, finishPoint, startPoint)
    end
"#,
        180,
    );
}

#[test]
fn mixed_top_matches_recorded_studio_waypoint_geometry() {
    scene(
        PRELUDE,
        r#"
    floor()
    box(160, floorTop + 4, 160, 24, 8, 24)
    local startPoint = Vector3.new(160, queryY, 160)
    local path = service:CreatePath({AgentRadius = 2})
    local cases = {
        {"out-149-156", 149, 156, 149, 157.5, 145, 157.5, 148, 156},
        {"out-149-159.5", 149, 159.5, 149, 159.5, 145, 159.5, 148, 159.5},
        {"out-149-160", 149, 160, 149, 160.5, 145, 160.5, 148, 160},
        {"out-149-160.5", 149, 160.5, 149, 160.5, 145, 160.5, 148, 160.5},
        {"out-149-164", 149, 164, 149, 162.5, 145, 162.5, 148, 164},
        {"out-171-156", 171, 156, 171, 157.5, 175, 157.5, 172, 156},
        {"out-171-159.5", 171, 159.5, 171, 159.5, 175, 159.5, 172, 159.5},
        {"out-171-160", 171, 160, 171, 159.5, 175, 159.5, 172, 160},
        {"out-171-160.5", 171, 160.5, 171, 160.5, 175, 160.5, 172, 160.5},
        {"out-171-164", 171, 164, 171, 162.5, 175, 162.5, 172, 164},
    }
    for _, case in ipairs(cases) do
        local id = case[1]
        local finishPoint = Vector3.new(case[2], queryY, case[3])
        path:ComputeAsync(startPoint, finishPoint)
        assert(path.Status == Enum.PathStatus.Success, id .. " status")
        local points = path:GetWaypoints()
        assert(#points == 6, id .. " count " .. #points)
        assert_waypoint(points[1], 160, 2009, 160)
        assert_waypoint(points[4], case[4], 2009, case[5])
        assert_waypoint(points[5], case[6], 2001, case[7])
        assert_waypoint(points[6], case[8], 2001, case[9])
        assert(points[1].Action == Enum.PathWaypointAction.Walk and points[1].Label == "Plastic")
        assert(points[4].Action == Enum.PathWaypointAction.Walk and points[4].Label == "Plastic")
        assert(points[5].Action == Enum.PathWaypointAction.Jump and points[5].Label == "Jump")
        assert(points[6].Action == Enum.PathWaypointAction.Walk and points[6].Label == "Plastic")
        for i = 1, 4 do
            assert(points[i].Position.Y == 2009, id .. " top y " .. i)
        end
        for i = 2, 4 do
            local a, b = points[i - 1].Position, points[i].Position
            assert((b - a).Magnitude <= 4.002, id .. " spacing " .. i)
        end
        no_path(path, finishPoint, startPoint)
    end
    local casesExact = {
        {"out-149-156", 149, 156, {
            {160, 2009, 160},
            {156.09947204589844, 2009, 159.11351013183594},
            {152.19894409179688, 2009, 158.22703552246094},
            {149, 2009, 157.5},
            {145, 2001, 157.5},
            {148, 2001, 156},
        }},
        {"mixed-top", 171, 160, {
            {160, 2009, 160},
            {163.99588012695312, 2009, 159.81837463378906},
            {167.99176025390625, 2009, 159.63673400878906},
            {171, 2009, 159.5},
            {175, 2001, 159.5},
            {172, 2001, 160},
        }},
    }
    for _, case in ipairs(casesExact) do
        path:ComputeAsync(startPoint, Vector3.new(case[2], queryY, case[3]))
        assert(path.Status == Enum.PathStatus.Success, case[1] .. " status")
        local points = path:GetWaypoints()
        assert(#points == #case[4], case[1] .. " count " .. #points)
        for i, expected in ipairs(case[4]) do
            assert_waypoint(points[i], expected[1], expected[2], expected[3])
        end
    end
"#,
        180,
    );
}

#[test]
fn mixed_top_takeoff_and_projected_landing_follow_measured_radii() {
    scene(
        PRELUDE,
        r#"
    floor()
    box(160, floorTop + 4, 160, 24, 8, 24)
    local startPoint = Vector3.new(160, queryY, 160)
    for _, radius in ipairs({1, 2, 3, 4}) do
        for _, item in ipairs({
            {149, 160.5, 147 - radius, 160, 149, 160.5},
            {171, 159.5, 173 + radius, -160, 171, 159.5},
        }) do
            local finishX, lateral, landingX, sideSign, takeoffX, takeoffZ = item[1], item[2], item[3], item[4], item[5], item[6]
            local finishPoint = Vector3.new(finishX, queryY, 160)
            local path = service:CreatePath({AgentRadius = radius})
            path:ComputeAsync(startPoint, finishPoint)
            assert(path.Status == Enum.PathStatus.Success, radius .. " " .. finishX .. " status")
            local points = path:GetWaypoints()
            local extra = radius >= 3 and 1 or 0
            assert(#points == 6 + extra, radius .. " " .. finishX .. " count " .. #points)
            assert_waypoint(points[1], 160, 2009, 160)
            if finishX == 149 then
                assert_waypoint(points[2], 156.00411987304688, 2009, 160.18162536621094)
                assert_waypoint(points[3], 152.00823974609375, 2009, 160.36326599121094)
            else
                assert_waypoint(points[2], 163.99588012695312, 2009, 159.81837463378906)
                assert_waypoint(points[3], 167.99176025390625, 2009, 159.63673400878906)
            end
            assert_waypoint(points[4], takeoffX, 2009, takeoffZ)
            assert_waypoint(points[5], landingX, 2001, takeoffZ)
            assert(points[4].Action == Enum.PathWaypointAction.Walk and points[4].Label == "Plastic")
            assert(points[5].Action == Enum.PathWaypointAction.Jump and points[5].Label == "Jump")
            if extra == 1 then
                local expected = {
                    [3] = {147.9691162109375, 160.0038604736328, 172.0308837890625, 159.9961395263672},
                    [4] = {146.9801483154297, 160.10198974609375, 173.0198516845703, 159.89801025390625},
                }
                local row = expected[radius]
                local x, z = finishX == 149 and row[1] or row[3], finishX == 149 and row[2] or row[4]
                assert_waypoint(points[6], x, 2001, z)
                assert(points[6].Action == Enum.PathWaypointAction.Walk and points[6].Label == "Plastic")
            end
            assert_waypoint(points[#points], finishX == 149 and 148 or 172, 2001, 160)
            assert(points[#points].Action == Enum.PathWaypointAction.Walk and points[#points].Label == "Plastic")
            no_path(path, finishPoint, startPoint)
            local walk = service:CreatePath({AgentRadius = radius, AgentCanJump = false})
            no_path(walk, startPoint, finishPoint)
            no_path(walk, finishPoint, startPoint)
        end
    end
"#,
        320,
    );
}

#[test]
fn mixed_top_spacing_and_z_axis_match_recorded_controls() {
    scene(
        PRELUDE,
        r#"
    floor()
    box(160, floorTop + 4, 160, 24, 8, 24)
    local startPoint = Vector3.new(160, queryY, 160)
    local counts = {
        ["x-1-2"]=10, ["z-1-2"]=10, ["x-2-2"]=10, ["z-2-2"]=10,
        ["x-4-2"]=11, ["z-4-2"]=11, ["x-1-3"]=7, ["z-1-3"]=7,
        ["x-2-3"]=8, ["z-2-3"]=8, ["x-4-3"]=8, ["z-4-3"]=8,
        ["x-1-4"]=6, ["z-1-4"]=6, ["x-2-4"]=6, ["z-2-4"]=6,
        ["x-4-4"]=7, ["z-4-4"]=7, ["x-1-6"]=5, ["z-1-6"]=5,
        ["x-2-6"]=5, ["z-2-6"]=5, ["x-4-6"]=5, ["z-4-6"]=5,
    }
    for _, spacing in ipairs({2, 3, 4, 6}) do
        for _, radius in ipairs({1, 2, 4}) do
            for _, axis in ipairs({"x", "z"}) do
                local id = axis .. "-" .. radius .. "-" .. spacing
                local finishPoint = axis == "x" and Vector3.new(171, queryY, 160)
                    or Vector3.new(160, queryY, 171)
                local path = service:CreatePath({AgentRadius = radius, WaypointSpacing = spacing})
                path:ComputeAsync(startPoint, finishPoint)
                assert(path.Status == Enum.PathStatus.Success, id .. " status")
                local points = path:GetWaypoints()
                assert(#points == counts[id], id .. " count " .. #points)
                local jumpIndex = nil
                for i, wp in ipairs(points) do
                    if wp.Action == Enum.PathWaypointAction.Jump then
                        assert(jumpIndex == nil, id .. " duplicate jump")
                        jumpIndex = i
                    end
                end
                assert(jumpIndex ~= nil, id .. " jump")
                local takeoff = points[jumpIndex - 1].Position
                local landing = points[jumpIndex].Position
                local finish = points[#points].Position
                if axis == "x" then
                    assert_waypoint(points[jumpIndex - 1], 171, 2009, 159.5)
                    assert_waypoint(points[jumpIndex], 173 + radius, 2001, 159.5)
                    assert_waypoint(points[#points], 172, 2001, 160)
                    landing = points[jumpIndex].Position
                else
                    assert_waypoint(points[jumpIndex - 1], 160.5, 2009, 171)
                    assert_waypoint(points[jumpIndex], 160.5, 2001, 173 + radius)
                    assert_waypoint(points[#points], 160, 2001, 172)
                end
                for i = 2, jumpIndex - 1 do
                    local a, b = points[i - 1].Position, points[i].Position
                    assert((b - a).Magnitude <= spacing + 0.002, id .. " top spacing " .. i)
                end
                for i = jumpIndex + 2, #points do
                    local a, b = points[i - 1].Position, points[i].Position
                    assert((b - a).Magnitude <= spacing + 0.002, id .. " ground spacing " .. i)
                end
                assert(takeoff == points[jumpIndex - 1].Position and finish == points[#points].Position)
            end
        end
    end
    local exact = {
        {"x-1-2", 1, 2, Vector3.new(171, queryY, 160), {
            {160, 2009, 160},
            {161.99794006347656, 2009, 159.9091796875},
            {163.99588012695312, 2009, 159.818359375},
            {165.9938201904297, 2009, 159.72755432128906},
            {167.99176025390625, 2009, 159.63673400878906},
            {169.9897003173828, 2009, 159.54592895507812},
            {171, 2009, 159.5},
            {174, 2001, 159.5},
            {172.05970764160156, 2001, 159.98507690429688},
            {172, 2001, 160},
        }},
        {"z-4-2", 4, 2, Vector3.new(160, queryY, 171), {
            {160, 2009, 160},
            {160.0908203125, 2009, 161.99794006347656},
            {160.181640625, 2009, 163.99588012695312},
            {160.27244567871094, 2009, 165.9938201904297},
            {160.36326599121094, 2009, 167.99176025390625},
            {160.45407104492188, 2009, 169.9897003173828},
            {160.5, 2009, 171},
            {160.5, 2001, 177},
            {160.30099487304688, 2001, 175.00991821289062},
            {160.10198974609375, 2001, 173.01983642578125},
            {160, 2001, 172},
        }},
    }
    for _, case in ipairs(exact) do
        local path = service:CreatePath({AgentRadius = case[2], WaypointSpacing = case[3]})
        path:ComputeAsync(startPoint, case[4])
        assert(path.Status == Enum.PathStatus.Success, case[1] .. " status")
        local points = path:GetWaypoints()
        assert(#points == #case[5], case[1] .. " count " .. #points)
        for i, expected in ipairs(case[5]) do
            assert_waypoint(points[i], expected[1], expected[2], expected[3])
        end
    end
"#,
        180,
    );
}

#[test]
fn mixed_top_requires_a_jump_and_a_clear_side_approach() {
    scene(
        PRELUDE,
        r#"
    floor()
    local block = box(160, floorTop + 4, 160, 24, 8, 24)
    local startPoint = Vector3.new(160, queryY, 160)
    local finishPoint = Vector3.new(171, queryY, 160)
    local still = service:CreatePath({AgentRadius = 2, AgentCanJump = false})
    no_path(still, startPoint, finishPoint)
    local approach = box(174, floorTop + 4, 160, 2, 8, 8)
    local path = service:CreatePath({AgentRadius = 2})
    no_path(path, startPoint, finishPoint)
    approach:Destroy()
    task.wait(0.25)
    path:ComputeAsync(startPoint, finishPoint)
    assert(path.Status == Enum.PathStatus.Success)
    block.Material = Enum.Material.Wood
    local closed = service:CreatePath({AgentRadius = 2, Costs = {Wood = math.huge}})
    closed:ComputeAsync(startPoint, finishPoint)
    assert(closed.Status == Enum.PathStatus.Success)
"#,
        180,
    );
}
