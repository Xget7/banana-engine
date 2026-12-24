use super::scene;

const PRELUDE: &str = r#"
local service = game:GetService("PathfindingService")
local function box(x, y, z, sx, sy, sz)
local p = Instance.new("Part")
p.Anchored = true
p.Size = Vector3.new(sx, sy, sz)
p.Position = Vector3.new(x, y, z)
p.Parent = workspace
return p
end
local function route(path, a, b)
path:ComputeAsync(a, b)
assert(path.Status == Enum.PathStatus.Success, "status " .. tostring(path.Status))
return path:GetWaypoints()
end
local function no_path(path, a, b)
path:ComputeAsync(a, b)
assert(path.Status == Enum.PathStatus.NoPath, "status " .. tostring(path.Status))
assert(#path:GetWaypoints() == 0)
end
local function assert_endpoints(points, a, b)
assert(points[1].Position == a and points[#points].Position == b)
end
local function assert_actions(points, expected, label)
assert(#points == #expected)
for i, action in ipairs(expected) do
    local wanted = action == "J" and Enum.PathWaypointAction.Jump or Enum.PathWaypointAction.Walk
    assert(points[i].Action == wanted, i .. " action")
    if action == "J" then
        assert(points[i].Label == "Jump", i .. " label " .. tostring(points[i].Label))
    else
        assert(points[i].Label == (label or "Plastic"), i .. " label " .. tostring(points[i].Label))
    end
end
end
local function assert_walk_only(points, label)
for i, wp in ipairs(points) do
    assert(wp.Action == Enum.PathWaypointAction.Walk, i .. " action")
    assert(wp.Label == (label or "Plastic"), i .. " label " .. tostring(wp.Label))
end
end
local function max_side(points, z)
local out = 0
for _, wp in ipairs(points) do
    out = math.max(out, math.abs(wp.Position.Z - z))
end
return out
end
"#;

#[test]
fn open_slabs_step_jump_and_detour_by_agent_can_jump() {
    scene(
        PRELUDE,
        r#"
    local floor = box(160, 1999.75, 160, 60, 1, 60)
    local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
    local modes = {
        { opts = { AgentRadius = 2, AgentCanJump = true }, jump = true },
        { opts = { AgentRadius = 2 }, jump = true },
        { opts = { AgentRadius = 2, AgentCanJump = false }, jump = false },
    }
    for _, mode in ipairs(modes) do
        local p = service:CreatePath(mode.opts)
        local base = route(p, a, b)
        assert_endpoints(base, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
        assert_actions(base, { "W", "W", "W", "W", "W", "W" })
    end
    for _, height in ipairs({ 1, 2, 3, 4, 5 }) do
        local slab = box(160, 1999.75 + height, 160, 14, 1, 14)
        task.wait()
        for _, mode in ipairs(modes) do
            local p = service:CreatePath(mode.opts)
            local points = route(p, a, b)
            if height == 1 then
                assert_actions(points, { "W", "W", "W", "W", "W", "W" })
                assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
            elseif mode.jump then
                assert_actions(points, { "W", "W", "J", "W", "W", "W", "J", "W" })
                assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
                local top = math.ceil(2000.25 + height)
                for i = 3, 6 do
                    assert(points[i].Position.Y == top, i .. " top height")
                end
                assert(points[7].Position.Y == 2001)
            else
                assert_walk_only(points)
                assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
                assert(#points > 8 and max_side(points, 160) >= 8.5)
            end
        end
        slab:Destroy()
        task.wait()
    end
"#,
        800,
    );
}

#[test]
fn channel_limits_step_jump_and_no_path_by_height() {
    scene(
        PRELUDE,
        r#"
    box(160, 1999.75, 160, 60, 1, 60)
    box(160, 2006.25, 152.5, 60, 12, 1)
    box(160, 2006.25, 167.5, 60, 12, 1)
    local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
    for _, height in ipairs({ 1, 1.75, 2, 4, 5.25, 6, 7 }) do
        local block = box(160, 2000.25 + height / 2, 160, 14, height, 14)
        task.wait()
        for _, can in ipairs({ true, false }) do
            local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = can })
            if height < 2 then
                local points = route(p, a, b)
                assert_actions(points, { "W", "W", "W", "W", "W", "W" })
                assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
            elseif height <= 6 and can then
                local points = route(p, a, b)
                assert_actions(points, { "W", "W", "J", "W", "W", "W", "J", "W" })
                assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
                local top = math.ceil(2000.25 + height)
                for i = 3, 6 do
                    assert(points[i].Position.Y == top, i .. " top height")
                end
                assert(points[7].Position.Y == 2001)
            else
                no_path(p, a, b)
            end
        end
        block:Destroy()
        task.wait()
    end
"#,
        800,
    );
}

#[test]
fn overhead_obstruction_blocks_jump_shortcut() {
    scene(
        PRELUDE,
        r#"
    box(160, 1999.75, 160, 60, 1, 60)
    local block = box(160, 2000.25 + 1, 160, 14, 2, 14)
    local ceiling = box(160, 2008.25, 160, 14, 8, 14)
    local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
    for _, can in ipairs({ true, false }) do
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = can })
        local points = route(p, a, b)
        assert_walk_only(points)
        assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
        assert(max_side(points, 160) >= 8.5)
    end
    ceiling:Destroy()
    block:Destroy()
    task.wait()
    box(160, 2006.25, 152.5, 60, 12, 1)
    box(160, 2006.25, 167.5, 60, 12, 1)
    block = box(160, 2000.25 + 1, 160, 14, 2, 14)
    ceiling = box(160, 2008.25, 160, 14, 8, 14)
    for _, can in ipairs({ true, false }) do
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = can })
        no_path(p, a, b)
    end
"#,
        600,
    );
}

#[test]
fn a_narrow_top_is_crossed_in_one_jump() {
    scene(
        PRELUDE,
        r#"
    box(160, 1999.75, 160, 60, 1, 60)
    box(160, 2006.25, 152.5, 60, 12, 1)
    box(160, 2006.25, 167.5, 60, 12, 1)
    box(160, 2000.25 + 1, 160, 2, 2, 14)
    local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
    local walker = service:CreatePath({ AgentRadius = 2, AgentCanJump = false })
    no_path(walker, a, b)
    local jumper = service:CreatePath({ AgentRadius = 2, AgentCanJump = true, WaypointSpacing = math.huge })
    local points = route(jumper, a, b)
    assert_actions(points, { "W", "W", "J", "W" })
    assert(points[2].Position.X == 156 and points[3].Position.X == 162)
"#,
        600,
    );
}

#[test]
fn costs_compare_jump_and_detour() {
    scene(
        PRELUDE,
        r#"
    box(160, 1999.75, 160, 60, 1, 60)
    local block = box(160, 2000.25 + 1, 160, 14, 2, 14)
    block.Material = Enum.Material.Wood
    local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
    local expensive = service:CreatePath({ AgentRadius = 2, Costs = { Wood = 100 } })
    local high = route(expensive, a, b)
    assert_walk_only(high)
    assert(max_side(high, 160) >= 8.5)
    local blocked = service:CreatePath({ AgentRadius = 2, Costs = { Wood = math.huge } })
    local avoided = route(blocked, a, b)
    assert_walk_only(avoided)
    assert(max_side(avoided, 160) >= 8.5)
    local cheap = service:CreatePath({ AgentRadius = 2, Costs = { Wood = 0.5 } })
    local jumped = route(cheap, a, b)
    assert(#jumped == 8)
    assert(jumped[3].Action == Enum.PathWaypointAction.Jump and jumped[3].Label == "Jump")
    assert(jumped[7].Action == Enum.PathWaypointAction.Jump and jumped[7].Label == "Jump")
    assert(jumped[1].Label == "Plastic" and jumped[2].Label == "Plastic" and jumped[8].Label == "Plastic")
    for i = 4, 6 do
        assert(jumped[i].Action == Enum.PathWaypointAction.Walk and jumped[i].Label == "Wood")
    end
"#,
        400,
    );
}

#[test]
fn full_wall_rejects_all_jump_modes() {
    scene(
        PRELUDE,
        r#"
    box(160, 1999.75, 160, 60, 1, 60)
    box(160, 2006.25, 160, 1, 12, 60)
    local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
    local modes = {
        { AgentRadius = 2, AgentCanJump = true },
        { AgentRadius = 2 },
        { AgentRadius = 2, AgentCanJump = false },
    }
    for _, opts in ipairs(modes) do
        local p = service:CreatePath(opts)
        no_path(p, a, b)
    end
"#,
        200,
    );
}

#[test]
fn projected_floor_gap_routes_stay_supported_across_reach_boundary() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    box(155, floorTop + 20, 155, 12, 40, 8)
    box(155, floorTop + 20, 173, 12, 40, 8)
    box(160, floorTop - 0.5, 153, 60, 1, 20)
    local third = box(160, floorTop - 0.5, 175, 60, 1, 20)
    local a, b = Vector3.new(149.5, queryY, 153), Vector3.new(149.5, queryY, 175)
    local function supported(point, gap)
        local x, z = point.X, point.Z
        if math.abs(x - 160) > 30.001 then
            return false
        end
        if gap == 0 then
            return z >= 143 - 0.001 and z <= 183 + 0.001
        end
        return (z >= 143 - 0.001 and z <= 163 + 0.001)
            or (z >= 163 + gap - 0.001 and z <= 183 + gap + 0.001)
    end
    local function surface(point, gap)
        local x, z = point.X, point.Z
        if math.abs(x - 160) > 30.001 then
            return false
        end
        if gap == 0 then
            return z >= 143 - 0.001 and z <= 183 + 0.001
        end
        return (z >= 143 - 0.001 and z <= 163 + 0.001)
            or (z >= 163 + gap - 0.001 and z <= 183 + gap + 0.001)
    end
    for _, gap in ipairs({0, 4.5, 5, 5.5, 6, 6.5, 7, 8}) do
        third.CFrame = CFrame.new(160, floorTop - 0.5, 173 + gap)
        task.wait(0.4)
        for _, jump in ipairs({true, false}) do
            local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = jump })
            for _, reverse in ipairs({false, true}) do
                local from, to = reverse and b or a, reverse and a or b
                local id = gap .. "-" .. tostring(jump) .. "-" .. tostring(reverse)
                if gap == 0 or (jump and gap <= 6.5) then
                    local points = route(p, from, to)
                    assert_endpoints(points, Vector3.new(149, 2001, reverse and 175 or 153), Vector3.new(149, 2001, reverse and 153 or 175))
                    local jumps, landing = 0, nil
                    for i, wp in ipairs(points) do
                        if wp.Action == Enum.PathWaypointAction.Jump then
                            assert(wp.Label == "Jump", id .. " jump label")
                            assert(surface(wp.Position, gap), id .. " jump surface " .. i .. " " .. tostring(wp.Position))
                            local edge = reverse and 163 or 163 + gap
                            local marker = wp.Position.Z
                            if reverse then
                                assert(marker <= edge + 0.001 and marker >= edge - 1.001, id .. " jump marker " .. marker)
                            else
                                assert(marker >= edge - 0.001 and marker <= edge + 1.001, id .. " jump marker " .. marker)
                            end
                            jumps = jumps + 1
                            landing = i
                        else
                            assert(supported(wp.Position, gap), id .. " support " .. i .. " " .. tostring(wp.Position))
                            assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
                        end
                    end
                    if gap == 0 then
                        assert(jumps == 0 and #points >= 2, id .. " walk " .. jumps)
                    else
                        assert(jumps == 1 and landing and landing > 1 and landing < #points, id .. " jumps " .. jumps)
                    end
                else
                    no_path(p, from, to)
                end
            end
        end
    end
"#,
        800,
    );
}

#[test]
fn floor_gap_controls_reject_full_obstruction_and_project_an_outside_goal() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    box(160, floorTop - 0.5, 153, 60, 1, 20)
    box(160, floorTop - 0.5, 177.5, 60, 1, 20)
    local a, b = Vector3.new(160, queryY, 153), Vector3.new(160, queryY, 175)
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    route(p, a, b)
    local wall = box(160, floorTop + 10, 165.75, 64, 20, 4)
    no_path(p, a, b)
    no_path(p, b, a)
    wall:Destroy()
    task.wait()
    local beyond = route(p, a, Vector3.new(160, queryY, 190))
    assert_endpoints(beyond, Vector3.new(160, 2001, 153), Vector3.new(160, 2001, 188))
    route(p, a, b)
    local roof = box(160, floorTop + 8, 165.75, 64, 10, 10)
    no_path(p, a, b)
    roof:Destroy()
    task.wait()
    route(p, a, b)
"#,
        240,
    );
}

#[test]
fn floor_gap_reach_requires_jump_and_valid_support_both_directions() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    box(55, floorTop + 20, 155, 12, 40, 8)
    box(55, floorTop + 20, 173, 12, 40, 8)
    box(160, floorTop - 0.5, 153, 60, 1, 20)
    local second = box(160, floorTop - 0.5, 173, 60, 1, 20)
    local a, b = Vector3.new(160, queryY, 153), Vector3.new(160, queryY, 175)
    local function supported(point, gap)
        local x, z = point.X, point.Z
        if math.abs(x - 160) > 28.001 then
            return false
        end
        if gap == 0 then
            return z >= 145 - 0.001 and z <= 181 + 0.001
        end
        return (z >= 145 - 0.001 and z <= 161 + 0.001)
            or (z >= 165 + gap - 0.001 and z <= 181 + gap + 0.001)
    end
    local function surface(point, gap)
        local x, z = point.X, point.Z
        if math.abs(x - 160) > 30.001 then
            return false
        end
        if gap == 0 then
            return z >= 143 - 0.001 and z <= 183 + 0.001
        end
        return (z >= 143 - 0.001 and z <= 163 + 0.001)
            or (z >= 163 + gap - 0.001 and z <= 183 + gap + 0.001)
    end
    for _, gap in ipairs({0, 2, 4, 4.5, 5, 5.5, 6, 6.5, 7, 7.5, 8}) do
        second.CFrame = CFrame.new(160, floorTop - 0.5, 173 + gap)
        task.wait(0.4)
        for _, jump in ipairs({true, false}) do
            local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = jump })
            for _, reverse in ipairs({false, true}) do
                local from, to = reverse and b or a, reverse and a or b
                local id = gap .. "-" .. tostring(jump) .. "-" .. tostring(reverse)
                if gap == 0 or (jump and gap <= 6.5) then
                    local points = route(p, from, to)
                    assert_endpoints(points, Vector3.new(160, 2001, reverse and 175 or 153), Vector3.new(160, 2001, reverse and 153 or 175))
                    local jumps, landing = 0, nil
                    for i, wp in ipairs(points) do
                        if wp.Action == Enum.PathWaypointAction.Jump then
                            assert(wp.Label == "Jump", id .. " jump label")
                            assert(surface(wp.Position, gap), id .. " jump surface " .. i .. " " .. tostring(wp.Position))
                            local edge = reverse and 163 or 163 + gap
                            local marker = wp.Position.Z
                            if reverse then
                                assert(marker <= edge + 0.001 and marker >= edge - 1.001, id .. " jump marker " .. marker)
                            else
                                assert(marker >= edge - 0.001 and marker <= edge + 1.001, id .. " jump marker " .. marker)
                            end
                            jumps = jumps + 1
                            landing = i
                        else
                            assert(supported(wp.Position, gap), id .. " support " .. i .. " " .. tostring(wp.Position))
                            assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
                        end
                    end
                    if gap == 0 then
                        assert(jumps == 0 and #points >= 2, id .. " walk " .. jumps)
                    else
                        assert(jumps == 1 and landing and landing > 1 and landing < #points, id .. " jumps " .. jumps)
                    end
                else
                    no_path(p, from, to)
                end
            end
        end
    end
"#,
        800,
    );
}

#[test]
fn floor_gap_grid_planes_match_phase_shift_boundaries() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    local first = box(160, floorTop - 0.5, 153, 60, 1, 20)
    local second = box(160, floorTop - 0.5, 173, 60, 1, 20)
    local rows = {
        { off = 0, ok = { true, true, false, false } },
        { off = 0.25, ok = { true, true, true, true } },
        { off = 0.5, ok = { true, true, true, true } },
        { off = 0.75, ok = { true, true, true, false } },
        { off = 1, ok = { true, true, false, false } },
    }
    local gaps = { 6.5, 6.75, 7, 7.25 }
    for _, row in ipairs(rows) do
        for index, gap in ipairs(gaps) do
            first.CFrame = CFrame.new(160, floorTop - 0.5, 153 + row.off)
            second.CFrame = CFrame.new(160, floorTop - 0.5, 173 + gap + row.off)
            task.wait(0.4)
            local a = Vector3.new(160, queryY, 153 + row.off)
            local b = Vector3.new(160, queryY, 175 + row.off)
            local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
            local still = service:CreatePath({ AgentRadius = 2, AgentCanJump = false })
            local nearFace = 163 + row.off
            local farFace = 163 + gap + row.off
            local function supported(point)
                local z = point.Z
                return math.abs(point.X - 160) <= 28.001
                    and ((z >= nearFace - 20 - 0.002 and z <= nearFace + 0.002)
                        or (z >= farFace - 0.002 and z <= farFace + 20 + 0.002))
            end
            for _, reverse in ipairs({false, true}) do
                local from, to = reverse and b or a, reverse and a or b
                local id = row.off .. "-" .. gap .. "-" .. tostring(reverse)
                no_path(still, from, to)
                if row.ok[index] then
                    local points = route(p, from, to)
                    assert_endpoints(points, Vector3.new(160, 2001, reverse and 175 + row.off or 153 + row.off), Vector3.new(160, 2001, reverse and 153 + row.off or 175 + row.off))
                    local jumps, landing = 0, nil
                    for i, wp in ipairs(points) do
                        assert(supported(wp.Position), id .. " support " .. i .. " " .. tostring(wp.Position))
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
        1600,
    );
}

#[test]
fn floor_gap_grid_planes_shift_reach_boundary() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    local first = box(160, floorTop - 0.5, 153.5, 60, 1, 20)
    local second = box(160, floorTop - 0.5, 173.5, 60, 1, 20)
    local a = Vector3.new(160, queryY, 153.5)
    local b = Vector3.new(160, queryY, 175.5)
    local gaps = { 0, 6.5, 7, 7.5 }
    local expected = { true, true, true, false }
    for index, gap in ipairs(gaps) do
        second.CFrame = CFrame.new(160, floorTop - 0.5, 173.5 + gap)
        task.wait(0.4)
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local still = service:CreatePath({ AgentRadius = 2, AgentCanJump = false })
        for _, reverse in ipairs({false, true}) do
            local from, to = reverse and b or a, reverse and a or b
            local id = gap .. "-" .. tostring(reverse)
            if expected[index] then
                local points = route(p, from, to)
                assert_endpoints(points, Vector3.new(160, 2001, reverse and 175.5 or 153.5), Vector3.new(160, 2001, reverse and 153.5 or 175.5))
                if gap > 0 then
                    local jumps = 0
                    for _, wp in ipairs(points) do
                        if wp.Action == Enum.PathWaypointAction.Jump then
                            assert(wp.Label == "Jump", id .. " jump label")
                            jumps = jumps + 1
                        else
                            assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action")
                        end
                    end
                    assert(jumps == 1, id .. " jumps " .. jumps)
                    no_path(still, from, to)
                else
                    route(still, from, to)
                end
            else
                no_path(p, from, to)
                no_path(still, from, to)
            end
        end
    end
"#,
        800,
    );
}

#[test]
fn floor_gap_grid_planes_handle_negative_reversed_and_cross_axes() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    local first = box(160, floorTop - 0.5, 160, 60, 1, 20)
    local second = box(160, floorTop - 0.5, 160, 60, 1, 20)
    local cases = {
        { axis = "z", nearFace = 163, farFace = 170, ok = false },
        { axis = "z", nearFace = 163.25, farFace = 170.5, ok = true },
        { axis = "z", nearFace = 163.75, farFace = 171, ok = false },
        { axis = "z", nearFace = -163, farFace = -170, ok = false },
        { axis = "z", nearFace = -163.25, farFace = -170.5, ok = true },
        { axis = "z", nearFace = -163.75, farFace = -171, ok = false },
        { axis = "x", nearFace = 163, farFace = 170, ok = false },
        { axis = "x", nearFace = 163.25, farFace = 170.5, ok = true },
        { axis = "x", nearFace = 163.75, farFace = 171, ok = false },
        { axis = "x", nearFace = -163, farFace = -170, ok = false },
        { axis = "x", nearFace = -163.25, farFace = -170.5, ok = true },
        { axis = "x", nearFace = -163.75, farFace = -171, ok = false },
    }
    for _, case in ipairs(cases) do
        local direction = case.farFace > case.nearFace and 1 or -1
        local startNear = case.nearFace - direction * 20
        local startFar = case.nearFace
        local endNear = case.farFace
        local endFar = case.farFace + direction * 20
        local startCoord = case.nearFace - direction * 10
        local finishCoord = case.farFace + direction * 10
        local a, b
        if case.axis == "z" then
            first.Size = Vector3.new(60, 1, 20)
            second.Size = Vector3.new(60, 1, 20)
            first.CFrame = CFrame.new(160, floorTop - 0.5, (startNear + startFar) * 0.5)
            second.CFrame = CFrame.new(160, floorTop - 0.5, (endNear + endFar) * 0.5)
            a = Vector3.new(160, queryY, startCoord)
            b = Vector3.new(160, queryY, finishCoord)
        else
            first.Size = Vector3.new(20, 1, 60)
            second.Size = Vector3.new(20, 1, 60)
            first.CFrame = CFrame.new((startNear + startFar) * 0.5, floorTop - 0.5, 160)
            second.CFrame = CFrame.new((endNear + endFar) * 0.5, floorTop - 0.5, 160)
            a = Vector3.new(startCoord, queryY, 160)
            b = Vector3.new(finishCoord, queryY, 160)
        end
        task.wait(0.4)
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local still = service:CreatePath({ AgentRadius = 2, AgentCanJump = false })
        for _, reverse in ipairs({false, true}) do
            local from, to = reverse and b or a, reverse and a or b
            local id = case.axis .. "-" .. case.nearFace .. "-" .. case.farFace .. "-" .. tostring(reverse)
            no_path(still, from, to)
            if case.ok then
                local points = route(p, from, to)
                assert_endpoints(points, Vector3.new(from.X, 2001, from.Z), Vector3.new(to.X, 2001, to.Z))
                local jumps = 0
                for _, wp in ipairs(points) do
                    if wp.Action == Enum.PathWaypointAction.Jump then
                        assert(wp.Label == "Jump", id .. " jump label")
                        jumps = jumps + 1
                    else
                        assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action")
                    end
                end
                assert(jumps == 1, id .. " jumps " .. jumps)
            else
                no_path(p, from, to)
            end
        end
    end
"#,
        1200,
    );
}

#[test]
fn floor_gap_clear_z_lanes_follow_grid_aligned_spacing() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    box(160, floorTop - 0.5, 153, 60, 1, 20)
    local second = box(160, floorTop - 0.5, 177, 60, 1, 20)
    local a, b = Vector3.new(160, queryY, 153), Vector3.new(160, queryY, 175)
    local function near(q, x, z)
        return math.abs(q.X - x) <= 0.002
            and math.abs(q.Y - 2001) <= 0.001
            and math.abs(q.Z - z) <= 0.002
    end
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    for _, gap in ipairs({4, 6}) do
        second.CFrame = CFrame.new(160, floorTop - 0.5, 177 + (gap - 4))
        task.wait(0.4)
        local points = route(p, a, b)
        local id = gap .. "-true"
        assert(#points == 6, id .. " count " .. #points)
        assert_actions(points, { "W", "W", "W", "J", "W", "W" })
        assert(near(points[1].Position, 160, 153), id .. " 1")
        assert(near(points[2].Position, 160.2849884033203, 156.98983764648438), id .. " 2 " .. tostring(points[2].Position))
        assert(near(points[3].Position, 160.5, 160), id .. " 3 " .. tostring(points[3].Position))
        local jumpZ = gap == 4 and 168 or 170
        local midX = gap == 4 and 160.2150115966797 or 160.10198974609375
        local midZ = gap == 4 and 171.98983764648438 or 173.9801483154297
        assert(near(points[4].Position, 160.5, jumpZ), id .. " 4 " .. tostring(points[4].Position))
        assert(near(points[5].Position, midX, midZ), id .. " 5 " .. tostring(points[5].Position))
        assert(near(points[6].Position, 160, 175), id .. " 6")
        local reverse = route(p, b, a)
        local rid = gap .. "-reverse"
        assert(#reverse == 4 + (gap == 4 and 3 or 2), rid .. " count " .. #reverse)
        assert_actions(reverse, gap == 4 and { "W", "W", "W", "J", "W", "W", "W" } or { "W", "W", "J", "W", "W", "W" })
        assert(near(reverse[1].Position, 160, 175), rid .. " 1")
        local takeoff = gap == 4 and reverse[3] or reverse[2]
        assert(near(takeoff.Position, 160.5, gap == 4 and 170 or 172), rid .. " takeoff")
        local jumpIndex = gap == 4 and 4 or 3
        assert(near(reverse[jumpIndex].Position, 160.5, 162), rid .. " jump " .. tostring(reverse[jumpIndex].Position))
        assert(near(reverse[#reverse].Position, 160, 153), rid .. " end")
    end
"#,
        400,
    );
}

#[test]
fn floor_gap_clear_x_lanes_follow_phase_shifted_spacing() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    box(-153.03125, floorTop - 0.5, 160, 20, 1, 60)
    box(-180.03125, floorTop - 0.5, 160, 20, 1, 60)
    local a, b = Vector3.new(-153, queryY, 160), Vector3.new(-175, queryY, 160)
    local function near(q, x, z)
        return math.abs(q.X - x) <= 0.002
            and math.abs(q.Y - 2001) <= 0.001
            and math.abs(q.Z - z) <= 0.002
    end
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    local points = route(p, a, b)
    assert(#points == 7, "count " .. #points)
    assert_actions(points, { "W", "W", "W", "W", "J", "W", "W" })
    assert(near(points[1].Position, -153, 160), "1")
    assert(near(points[2].Position, -156.99221801757812, 159.75048828125), "2 " .. tostring(points[2].Position))
    assert(near(points[3].Position, -160.9844207763672, 159.5009765625), "3 " .. tostring(points[3].Position))
    assert(near(points[4].Position, -161, 159.5), "4 " .. tostring(points[4].Position))
    assert(near(points[5].Position, -171, 159.5), "5 " .. tostring(points[5].Position))
    assert(near(points[6].Position, -174.9691162109375, 159.9961395263672), "6 " .. tostring(points[6].Position))
    assert(near(points[7].Position, -175, 160), "7")
    local reverse = route(p, b, a)
    assert(#reverse == 6, "reverse count " .. #reverse)
    assert_actions(reverse, { "W", "W", "J", "W", "W", "W" })
    assert(near(reverse[1].Position, -175, 160), "r1")
    assert(near(reverse[2].Position, -173, 159.5), "r2 " .. tostring(reverse[2].Position))
    assert(near(reverse[3].Position, -163, 159.5), "r3 " .. tostring(reverse[3].Position))
    assert(near(reverse[4].Position, -159.00498962402344, 159.6997528076172), "r4 " .. tostring(reverse[4].Position))
    assert(near(reverse[5].Position, -155.00997924804688, 159.89950561523438), "r5 " .. tostring(reverse[5].Position))
    assert(near(reverse[6].Position, -153, 160), "r6")
"#,
        400,
    );
}

#[test]
fn floor_gap_jump_stays_inside_a_narrow_strip() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    box(160, floorTop - 0.5, 153, 4.5, 1, 20)
    box(160, floorTop - 0.5, 177, 4.5, 1, 20)
    local a, b = Vector3.new(160, queryY, 153), Vector3.new(160, queryY, 175)
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    local points = route(p, a, b)
    assert_endpoints(points, Vector3.new(160, 2001, 153), Vector3.new(160, 2001, 175))
    local jumps = 0
    for i, wp in ipairs(points) do
        assert(math.abs(wp.Position.X - 160) <= 0.501, i .. " x " .. tostring(wp.Position.X))
        if wp.Action == Enum.PathWaypointAction.Jump then
            assert(wp.Label == "Jump", i .. " jump label")
            assert(wp.Position.X == 160.5 and points[i - 1].Position.X == 160.5, i .. " lane")
            jumps = jumps + 1
        else
            assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", i .. " action")
        end
    end
    assert(jumps == 1, "jumps " .. jumps)
"#,
        300,
    );
}

#[test]
fn floor_gap_grid_rule_keeps_obstruction_and_rotated_controls() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    local first = box(160, floorTop - 0.5, 153.25, 60, 1, 20)
    local second = box(160, floorTop - 0.5, 180.5, 60, 1, 20)
    local a = Vector3.new(160, queryY, 153.25)
    local b = Vector3.new(160, queryY, 175.25)
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    route(p, a, b)
    route(p, b, a)
    local wall = box(160, floorTop + 10, 166.875, 64, 20, 4)
    no_path(p, a, b)
    no_path(p, b, a)
    wall:Destroy()
    task.wait()
    route(p, a, b)
    local roof = box(160, floorTop + 8, 166.875, 64, 10, 10)
    no_path(p, a, b)
    no_path(p, b, a)
    roof:Destroy()
    first:Destroy()
    second:Destroy()
    task.wait(0.4)
    local half = math.sqrt(2) * 10
    local left = box(160, floorTop - 0.5, 163.25 - half, 20, 1, 20)
    left.CFrame = CFrame.new(160, floorTop - 0.5, 163.25 - half) * CFrame.Angles(0, math.pi / 4, 0)
    local right = box(160, floorTop - 0.5, 170.5 + half, 20, 1, 20)
    right.CFrame = CFrame.new(160, floorTop - 0.5, 170.5 + half) * CFrame.Angles(0, math.pi / 4, 0)
    task.wait(0.4)
    local c = Vector3.new(160, queryY, 150)
    local d = Vector3.new(160, queryY, 185)
    no_path(p, c, d)
    right.CFrame = CFrame.new(160, floorTop - 0.5, 169.25 + half) * CFrame.Angles(0, math.pi / 4, 0)
    task.wait(0.4)
    route(p, c, d)
    route(p, d, c)
"#,
        600,
    );
}

#[test]
fn floor_gap_clear_directions_ignore_translation_z_rounding() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.75
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    for _, z in ipairs({ 160, 1568, 1696, 3680, 3936, 4768 }) do
        for _, shift in ipairs({ -0.125, 0.125 }) do
            local left = box(-153 + shift, floorTop - 0.5, z, 20, 1, 60)
            local right = box(-180 + shift, floorTop - 0.5, z, 20, 1, 60)
            task.wait(0.4)
            local a = Vector3.new(-153 + shift, queryY, z)
            local b = Vector3.new(-175 + shift, queryY, z)
            local id = string.format("z=%d shift=%.3f", z, shift)
            local forward = route(p, a, b)
            assert(#forward == 6, id .. " forward count " .. #forward)
            assert_endpoints(forward, a, b)
            assert_actions(forward, { "W", "W", "W", "J", "W", "W" })
            local reverse = route(p, b, a)
            assert(#reverse == 6, id .. " reverse count " .. #reverse)
            assert_endpoints(reverse, b, a)
            assert_actions(reverse, { "W", "W", "J", "W", "W", "W" })
            left:Destroy()
            right:Destroy()
            task.wait(0.1)
        end
    end
"#,
        600,
    );
}

#[test]
fn floor_gap_overhead_ceiling_detours_laterally_and_rejects_full_width() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    local leftX = -153
    local rightX = -180
    local shift = 0.5
    local z = -160
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    local function near(a, b) return math.abs(a - b) <= 0.002 end
    local function check(id, path, a, b, lane, marker, count)
        local points = route(path, a, b)
        assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
        assert(#points == count, id .. " count " .. #points)
        local jumps = 0
        for i, wp in ipairs(points) do
            assert(near(wp.Position.Y, 2001), id .. " y " .. i)
            if wp.Action == Enum.PathWaypointAction.Jump then
                assert(wp.Label == "Jump", id .. " jump label")
                assert(near(wp.Position.X, marker), id .. " marker " .. tostring(wp.Position.X))
                assert(near(wp.Position.Z, lane), id .. " lane " .. tostring(wp.Position.Z))
                jumps = jumps + 1
            else
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
            end
        end
        assert(jumps == 1, id .. " jumps " .. jumps)
    end
    local function setup(width)
        local left = box(leftX + shift, floorTop - 0.5, z, 20, 1, 60)
        local right = box(rightX + shift, floorTop - 0.5, z, 20, 1, 60)
        local ceiling = box(-166, 2011.625, z, 14, 1, width)
        task.wait(0.3)
        return left, right, ceiling
    end
    local a = Vector3.new(leftX + shift, queryY, z)
    local b = Vector3.new(rightX + 5 + shift, queryY, z)
    for _, case in ipairs({
        { width = 6, lane = -163.5, forward = 7, reverse = 7 },
        { width = 14, lane = -167.5, forward = 8, reverse = 8 },
        { width = 50, lane = -185.5, forward = 16, reverse = 16 },
    }) do
        local left, right, ceiling = setup(case.width)
        local id = "width=" .. case.width
        check(id, p, a, b, case.lane, -170, case.forward)
        check(id .. "-reverse", p, b, a, case.lane, -162, case.reverse)
        ceiling.CFrame = CFrame.new(-166, 2012.125, z)
        task.wait(0.3)
        check(id .. "-raised", p, a, b, case.lane, -170, case.forward)
        check(id .. "-raised-reverse", p, b, a, case.lane, -162, case.reverse)
        ceiling:Destroy()
        left:Destroy()
        right:Destroy()
        task.wait(0.3)
    end
    for _, width in ipairs({ 64 }) do
        local left, right, ceiling = setup(width)
        no_path(p, a, b)
        no_path(p, b, a)
        ceiling.CFrame = CFrame.new(-166, 2012.125, z)
        task.wait(0.3)
        no_path(p, a, b)
        no_path(p, b, a)
        ceiling:Destroy()
        left:Destroy()
        right:Destroy()
        task.wait(0.3)
    end
    local left, right, ceiling = setup(6)
    ceiling.CFrame = CFrame.new(-166, 2011.625, -145)
    task.wait(0.3)
    local clear = route(p, a, b)
    assert_endpoints(clear, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
    assert(#clear == 6, "off-lane control count " .. #clear)
    for i, wp in ipairs(clear) do
        if wp.Action == Enum.PathWaypointAction.Jump then
            assert(near(wp.Position.Z, -160.5), "off-lane control lane " .. tostring(wp.Position.Z))
        end
    end
    ceiling:Destroy()
    left:Destroy()
    right:Destroy()
    task.wait(0.3)
    local vLeft = box(leftX + shift, floorTop - 0.5, 600, 20, 1, 60)
    local vRight = box(rightX + shift, floorTop - 0.5, 600, 20, 1, 60)
    local vCeiling = box(-166, 2011.625, 600, 14, 1, 14)
    task.wait(0.3)
    local va = Vector3.new(leftX + shift, queryY, 600)
    local vb = Vector3.new(rightX + 5 + shift, queryY, 600)
    check("vertical-zero", p, va, vb, 592.5, -170, 8)
    check("vertical-zero-reverse", p, vb, va, 592.5, -162, 8)
    vCeiling.CFrame = CFrame.new(-166, 2012.125, 600)
    task.wait(0.3)
    check("vertical-half", p, va, vb, 592.5, -170, 8)
    check("vertical-half-reverse", p, vb, va, 592.5, -162, 8)
    vCeiling.CFrame = CFrame.new(-166, 2011.625, 600)
    task.wait(0.3)
    check("vertical-return", p, va, vb, 592.5, -170, 8)
    check("vertical-return-reverse", p, vb, va, 592.5, -162, 8)
    vCeiling.CFrame = CFrame.new(-166, 2011.625 + 0.19921875, 600)
    task.wait(0.3)
    check("vertical-delta", p, va, vb, 592.5, -170, 8)
    check("vertical-delta-reverse", p, vb, va, 592.5, -162, 8)
    vCeiling.CFrame = CFrame.new(-166, 2011.625 + 0.2001953125, 600)
    task.wait(0.3)
    check("vertical-above", p, va, vb, 592.5, -170, 8)
    check("vertical-above-reverse", p, vb, va, 592.5, -162, 8)
    vCeiling:Destroy()
    vLeft:Destroy()
    vRight:Destroy()
    task.wait(0.3)
    local fLeft = box(leftX + shift, floorTop - 0.5, 7936, 20, 1, 60)
    local fRight = box(rightX + shift, floorTop - 0.5, 7936, 20, 1, 60)
    local fCeiling = box(-166, 2011.625 + 0.19921875, 7936, 14, 1, 14)
    task.wait(0.3)
    local fa = Vector3.new(leftX + shift, floorTop + 0.75, 7936)
    local fb = Vector3.new(rightX + 5 + shift, floorTop + 0.75, 7936)
    check("vertical-fresh", p, fa, fb, 7928.5, -170, 8)
    check("vertical-fresh-reverse", p, fb, fa, 7928.5, -162, 8)
    fCeiling:Destroy()
    fLeft:Destroy()
    fRight:Destroy()
    task.wait(0.3)
    local narrowLeft = box(leftX + shift, floorTop - 0.5, 400, 20, 1, 8)
    local narrowRight = box(rightX + shift, floorTop - 0.5, 400, 20, 1, 8)
    local narrowCeiling = box(-166, 2011.625, 400, 14, 1, 10)
    task.wait(0.3)
    local c = Vector3.new(leftX + shift, queryY, 400)
    local d = Vector3.new(rightX + 5 + shift, queryY, 400)
    no_path(p, c, d)
    no_path(p, d, c)
    narrowCeiling:Destroy()
    narrowLeft:Destroy()
    narrowRight:Destroy()
    task.wait(0.2)
"#,
        1200,
    );
}

#[test]
fn floor_gap_overhead_ceiling_detours_on_swapped_axis() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    local x = -160
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    local function near(a, b) return math.abs(a - b) <= 0.002 end
    local function check(id, path, a, b, lane, marker, count)
        local points = route(path, a, b)
        assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
        assert(#points == count, id .. " count " .. #points)
        local jumps = 0
        for i, wp in ipairs(points) do
            assert(near(wp.Position.Y, 2001), id .. " y " .. i)
            if wp.Action == Enum.PathWaypointAction.Jump then
                assert(wp.Label == "Jump", id .. " jump label")
                assert(near(wp.Position.Z, marker), id .. " marker " .. tostring(wp.Position.Z))
                assert(near(wp.Position.X, lane), id .. " lane " .. tostring(wp.Position.X))
                jumps = jumps + 1
            else
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
            end
        end
        assert(jumps == 1, id .. " jumps " .. jumps)
    end
    local first = box(x, floorTop - 0.5, 153.5, 60, 1, 20)
    local second = box(x, floorTop - 0.5, 180.5, 60, 1, 20)
    local ceiling = box(x, 2011.625, 166, 6, 1, 14)
    task.wait(0.3)
    local a = Vector3.new(x, queryY, 153.5)
    local b = Vector3.new(x, queryY, 175.5)
    check("z-axis", p, a, b, -156.5, 171, 7)
    check("z-axis-reverse", p, b, a, -156.5, 163, 7)
    ceiling.CFrame = CFrame.new(x, 2012.125, 166)
    task.wait(0.3)
    check("z-axis-raised", p, a, b, -156.5, 171, 7)
    check("z-axis-raised-reverse", p, b, a, -156.5, 163, 7)
    ceiling.Size = Vector3.new(64, 1, 14)
    task.wait(0.3)
    no_path(p, a, b)
    no_path(p, b, a)
    ceiling:Destroy()
    task.wait(0.2)
    local narrowFirst = box(x, floorTop - 0.5, 553.5, 8, 1, 20)
    local narrowSecond = box(x, floorTop - 0.5, 580.5, 8, 1, 20)
    local narrowCeiling = box(x, 2011.625, 566, 10, 1, 14)
    task.wait(0.3)
    local c = Vector3.new(x, queryY, 553.5)
    local d = Vector3.new(x, queryY, 575.5)
    no_path(p, c, d)
    no_path(p, d, c)
    narrowCeiling:Destroy()
    narrowFirst:Destroy()
    narrowSecond:Destroy()
    first:Destroy()
    second:Destroy()
    task.wait(0.2)
"#,
        800,
    );
}

#[test]
fn floor_gap_overhead_detour_lanes_follow_cell_quantization() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.25
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    local function near(a, b) return math.abs(a - b) <= 0.002 end
    local function check(id, a, b, lane, count)
        local points = route(p, a, b)
        assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
        assert(#points == count, id .. " count " .. #points)
        local jumps = 0
        for i, wp in ipairs(points) do
            if wp.Action == Enum.PathWaypointAction.Jump then
                assert(wp.Label == "Jump", id .. " jump label")
                assert(near(wp.Position.Z, lane), id .. " lane " .. tostring(wp.Position.Z))
                jumps = jumps + 1
            else
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
            end
        end
        assert(jumps == 1, id .. " jumps " .. jumps)
    end
    local left = box(-152.5, floorTop - 0.5, -160, 20, 1, 60)
    local right = box(-179.5, floorTop - 0.5, -160, 20, 1, 60)
    local ceiling = box(-166, 2011.625, -158.25, 14, 1, 6)
    task.wait(0.3)
    local a = Vector3.new(-152.5, queryY, -160)
    local b = Vector3.new(-174.5, queryY, -160)
    check("lower-fraction", a, b, -162.5, 6)
    check("lower-fraction-reverse", b, a, -162.5, 6)
    ceiling:Destroy()
    left:Destroy()
    right:Destroy()
    task.wait(0.2)
    left = box(-152.5, floorTop - 0.5, 7168, 20, 1, 60)
    right = box(-179.5, floorTop - 0.5, 7168, 20, 1, 60)
    ceiling = box(-166, 2011.625, 7165.25, 14, 1, 6)
    task.wait(0.3)
    a = Vector3.new(-152.5, floorTop + 0.75, 7168)
    b = Vector3.new(-174.5, floorTop + 0.75, 7168)
    check("upper-fraction", a, b, 7161.5, 7)
    check("upper-fraction-reverse", b, a, 7161.5, 7)
"#,
        500,
    );
}

#[test]
fn floor_gap_default_lanes_follow_mirrored_grid_phase() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.75
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    local function near(a, b) return math.abs(a - b) <= 0.002 end
    local function check(id, a, b, lane)
        local points = route(p, a, b)
        assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
        assert(#points == 7, id .. " count " .. #points)
        assert_actions(points, { "W", "W", "W", "J", "W", "W", "W" })
        assert(near(points[4].Position.X, lane), id .. " lane " .. tostring(points[4].Position.X))
    end
    box(6912, floorTop - 0.5, -152.5, 60, 1, 20)
    box(6912, floorTop - 0.5, -179.5, 60, 1, 20)
    box(7040, floorTop - 0.5, -152.25, 60, 1, 20)
    box(7040, floorTop - 0.5, -179.25, 60, 1, 20)
    box(7168, floorTop - 0.5, -151.75, 60, 1, 20)
    box(7168, floorTop - 0.5, -178.75, 60, 1, 20)
    box(-152.5, floorTop - 0.5, 6912, 20, 1, 60)
    box(-179.5, floorTop - 0.5, 6912, 20, 1, 60)
    box(160, floorTop - 0.5, 153, 60, 1, 20)
    box(160, floorTop - 0.5, 179, 60, 1, 20)
    task.wait(0.3)
    local a = Vector3.new(6912, queryY, -152.5)
    local b = Vector3.new(6912, queryY, -179.5)
    check("z-far-forward", a, b, 6911.5)
    check("z-far-reverse", b, a, 6911.5)
    a = Vector3.new(7040, queryY, -152.25)
    b = Vector3.new(7040, queryY, -179.25)
    check("z-grid25-forward", a, b, 7039.5)
    check("z-grid25-reverse", b, a, 7039.5)
    a = Vector3.new(7168, queryY, -151.75)
    b = Vector3.new(7168, queryY, -178.75)
    check("z-grid75-forward", a, b, 7167.5)
    check("z-grid75-reverse", b, a, 7167.5)
    local c = Vector3.new(-152.5, queryY, 6912)
    local d = Vector3.new(-179.5, queryY, 6912)
    local points = route(p, c, d)
    assert_endpoints(points, Vector3.new(c.X, 2001, c.Z), Vector3.new(d.X, 2001, d.Z))
    assert_actions(points, { "W", "W", "W", "J", "W", "W", "W" })
    assert(near(points[4].Position.Z, 6911.5), "x-far-forward lane " .. tostring(points[4].Position.Z))
    points = route(p, d, c)
    assert_endpoints(points, Vector3.new(d.X, 2001, d.Z), Vector3.new(c.X, 2001, c.Z))
    assert_actions(points, { "W", "W", "W", "J", "W", "W", "W" })
    assert(near(points[4].Position.Z, 6911.5), "x-far-reverse lane " .. tostring(points[4].Position.Z))
    for _, x in ipairs({ 159.25, 159.75 }) do
        local e = Vector3.new(x, queryY, 153)
        local f = Vector3.new(x, queryY, 175)
        local nearPoints = route(p, e, f)
        assert_endpoints(nearPoints, Vector3.new(e.X, 2001, e.Z), Vector3.new(f.X, 2001, f.Z))
        assert(#nearPoints == 6, "z-near-" .. x .. " count " .. #nearPoints)
        assert_actions(nearPoints, { "W", "W", "W", "J", "W", "W" })
        assert(near(nearPoints[4].Position.X, 159.5), "z-near-" .. x .. " lane " .. tostring(nearPoints[4].Position.X))
    end
"#,
        400,
    );
}

#[test]
fn floor_gap_high_overhead_blocks_negative_mirrored_directions() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local queryY = floorTop + 0.75
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    local function near(a, b) return math.abs(a - b) <= 0.002 end
    local scenes = {
        { sign = 1, dx = 0, forward = false, reverse = true },
        { sign = 1, dx = -5, forward = true, reverse = true },
        { sign = 1, dx = 5, forward = false, reverse = true },
        { sign = 1, dx = -25, forward = true, reverse = true },
        { sign = 1, dx = 25, forward = true, reverse = true },
        { sign = -1, dx = 0, forward = true, reverse = false },
        { sign = -1, dx = -5, forward = true, reverse = false },
        { sign = -1, dx = 5, forward = true, reverse = true },
        { sign = -1, dx = -25, forward = true, reverse = true },
        { sign = -1, dx = 25, forward = true, reverse = true },
    }
    for index, item in ipairs(scenes) do
        local x = 6912 + (index - 1) * 128
        item.x = x
        box(x, floorTop - 0.5, -152.5 * item.sign, 60, 1, 20)
        box(x, floorTop - 0.5, -179.5 * item.sign, 60, 1, 20)
        box(x, 2030, (-166 + item.dx) * item.sign, 64, 1, 14)
    end
    box(-152.5, floorTop - 0.5, 7552, 20, 1, 60)
    box(-179.5, floorTop - 0.5, 7552, 20, 1, 60)
    box(-166, 2030, 7552, 14, 1, 6)
    box(-152.5, floorTop - 0.5, 7680, 20, 1, 60)
    box(-179.5, floorTop - 0.5, 7680, 20, 1, 60)
    box(-166, 2030, 7680, 14, 1, 64)
    task.wait(0.4)
    local function check_mirror(item)
        local a = Vector3.new(item.x, queryY, -152.5 * item.sign)
        local b = Vector3.new(item.x, queryY, -179.5 * item.sign)
        local id = "sign" .. item.sign .. "dx" .. item.dx
        if item.forward then
            local points = route(p, a, b)
            assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
            assert(#points == 7, id .. " forward count " .. #points)
            assert_actions(points, { "W", "W", "W", "J", "W", "W", "W" })
            assert(near(points[4].Position.X, item.x - 0.5), id .. " forward lane " .. tostring(points[4].Position.X))
        else
            no_path(p, a, b)
        end
        if item.reverse then
            local points = route(p, b, a)
            assert_endpoints(points, Vector3.new(b.X, 2001, b.Z), Vector3.new(a.X, 2001, a.Z))
            assert(#points == 7, id .. " reverse count " .. #points)
            assert_actions(points, { "W", "W", "W", "J", "W", "W", "W" })
            assert(near(points[4].Position.X, item.x - 0.5), id .. " reverse lane " .. tostring(points[4].Position.X))
        else
            no_path(p, b, a)
        end
    end
    for _, item in ipairs(scenes) do
        check_mirror(item)
    end
    local a = Vector3.new(-152.5, queryY, 7552)
    local b = Vector3.new(-174.5, queryY, 7552)
    local forward = route(p, a, b)
    assert_endpoints(forward, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
    assert(#forward == 7, "hc6 forward count " .. #forward)
    assert_actions(forward, { "W", "W", "W", "W", "J", "W", "W" })
    assert(near(forward[5].Position.Z, 7548.5), "hc6 forward lane " .. tostring(forward[5].Position.Z))
    local reverse = route(p, b, a)
    assert_endpoints(reverse, Vector3.new(b.X, 2001, b.Z), Vector3.new(a.X, 2001, a.Z))
    assert(#reverse == 6, "hc6 reverse count " .. #reverse)
    assert_actions(reverse, { "W", "W", "J", "W", "W", "W" })
    assert(near(reverse[3].Position.Z, 7551.5), "hc6 reverse lane " .. tostring(reverse[3].Position.Z))
    a = Vector3.new(-152.5, queryY, 7680)
    b = Vector3.new(-174.5, queryY, 7680)
    no_path(p, a, b)
    reverse = route(p, b, a)
    assert_endpoints(reverse, Vector3.new(b.X, 2001, b.Z), Vector3.new(a.X, 2001, a.Z))
    assert(#reverse == 6, "hc64 reverse count " .. #reverse)
    assert_actions(reverse, { "W", "W", "J", "W", "W", "W" })
    assert(near(reverse[3].Position.Z, 7679.5), "hc64 reverse lane " .. tostring(reverse[3].Position.Z))
"#,
        400,
    );
}

#[test]
fn floor_gap_overhead_height_boundary_allows_positive_travel_at_2013_5() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local centerY = floorTop - 0.5
    local queryY = floorTop + 0.75
    local leftX = -153
    local rightX = -180
    local shift = 0.5
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    local function near(a, b) return math.abs(a - b) <= 0.002 end
    local trials = {
        { y = 2013.125, reverse = false },
        { y = 2013.49, reverse = false },
        { y = 2013.5, reverse = true },
        { y = 2013.75, reverse = true },
        { y = 2013.875, reverse = true },
    }
    for i, trial in ipairs(trials) do
        local z = 6912 + (i - 1) * 256
        local left = box(leftX + shift, centerY, z, 20, 1, 60)
        local right = box(rightX + shift, centerY, z, 20, 1, 60)
        local ceiling = box(-166, trial.y, z, 14, 1, 64)
        task.wait(0.2)
        local a = Vector3.new(leftX + shift, queryY, z)
        local b = Vector3.new(rightX + 5 + shift, queryY, z)
        local id = tostring(trial.y)
        no_path(p, a, b)
        if trial.reverse then
            local points = route(p, b, a)
            assert(#points == 6, id .. " reverse count " .. #points)
            assert_actions(points, { "W", "W", "J", "W", "W", "W" })
            assert_endpoints(points, Vector3.new(b.X, 2001, z), Vector3.new(a.X, 2001, z))
            assert(near(points[2].Position.X, -172) and near(points[2].Position.Z, z - 0.5), id .. " reverse takeoff")
            assert(near(points[3].Position.X, -162) and near(points[3].Position.Z, z - 0.5), id .. " reverse marker")
        else
            no_path(p, b, a)
        end
        left:Destroy()
        right:Destroy()
        ceiling:Destroy()
        task.wait(0.2)
    end
"#,
        800,
    );
}

#[test]
fn floor_gap_low_ceiling_lanes_match_measured_offsets_both_directions() {
    scene(
        PRELUDE,
        r#"
    local floorTop = 2000.25
    local centerY = floorTop - 0.5
    local queryY = floorTop + 0.75
    local leftSlabX = -152.5
    local rightSlabX = -179.5
    local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
    local function near(a, b) return math.abs(a - b) <= 0.002 end
    local function check(id, points, forward, a, b, lane, marker)
        assert(#points == #forward, id .. " count " .. #points)
        assert_actions(points, forward)
        assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
        local jumps = 0
        for i, wp in ipairs(points) do
            assert(near(wp.Position.Y, 2001), id .. " y " .. i)
            if wp.Action == Enum.PathWaypointAction.Jump then
                assert(near(wp.Position.X, marker), id .. " marker " .. tostring(wp.Position.X))
                assert(near(wp.Position.Z, lane), id .. " lane " .. tostring(wp.Position.Z))
                jumps += 1
            end
        end
        assert(jumps == 1, id .. " jumps " .. jumps)
    end
    local trials = {
        { id = "offset-pos-6", z = 6912, offset = 2.25, depth = 6, lane = 6910.5,
            forward = { "W", "W", "W", "J", "W", "W" },
            reverse = { "W", "W", "J", "W", "W", "W" } },
        { id = "offset-neg-6", z = 6912, offset = -2.25, depth = 6, lane = 6905.5,
            forward = { "W", "W", "W", "W", "J", "W", "W" },
            reverse = { "W", "W", "W", "J", "W", "W", "W" } },
        { id = "offset-pos-14", z = 6912, offset = 4.25, depth = 14, lane = 6908.5,
            forward = { "W", "W", "W", "W", "J", "W", "W" },
            reverse = { "W", "W", "W", "J", "W", "W", "W" } },
        { id = "offset-neg-14", z = 6912, offset = -4.25, depth = 14, lane = 6915.5,
            forward = { "W", "W", "W", "W", "J", "W", "W" },
            reverse = { "W", "W", "W", "J", "W", "W", "W" } },
        { id = "lat-offset-neg1-25-d6", z = 7040, offset = -1.25, depth = 6, lane = 7034.5,
            forward = { "W", "W", "W", "W", "J", "W", "W" },
            reverse = { "W", "W", "W", "J", "W", "W", "W" } },
        { id = "lat-offset-neg2-75-d6", z = 7168, offset = -2.75, depth = 6, lane = 7161.5,
            forward = { "W", "W", "W", "W", "J", "W", "W" },
            reverse = { "W", "W", "W", "J", "W", "W", "W" } },
        { id = "lat-offset-neg2-25-d10", z = 7296, offset = -2.25, depth = 10, lane = 7287.5,
            forward = { "W", "W", "W", "W", "J", "W", "W", "W" },
            reverse = { "W", "W", "W", "W", "J", "W", "W", "W", "W" } },
        { id = "lane3", z = 8064, offset = -3.25, depth = 10, lane = 8054.5,
            forward = { "W", "W", "W", "W", "W", "J", "W", "W", "W" },
            reverse = { "W", "W", "W", "W", "J", "W", "W", "W", "W" } },
        { id = "lane5", z = 8320, offset = -4.25, depth = 10, lane = 8321.5,
            forward = { "W", "W", "W", "J", "W", "W" },
            reverse = { "W", "W", "J", "W", "W", "W" } },
        { id = "lat-offset-neg6-75-d14", z = 7424, offset = -6.75, depth = 14, lane = 7425.5,
            forward = { "W", "W", "W", "J", "W", "W" },
            reverse = { "W", "W", "J", "W", "W", "W" } },
    }
    for _, trial in ipairs(trials) do
        local left = box(leftSlabX, centerY, trial.z, 20, 1, 60)
        local right = box(rightSlabX, centerY, trial.z, 20, 1, 60)
        local ceiling = box(-166, 2011.625, trial.z + trial.offset, 14, 1, trial.depth)
        task.wait(0.2)
        local a = Vector3.new(leftSlabX, queryY, trial.z)
        local b = Vector3.new(-174.5, queryY, trial.z)
        check(trial.id, route(p, a, b), trial.forward, a, b, trial.lane, -170)
        check(trial.id .. "-reverse", route(p, b, a), trial.reverse, b, a, trial.lane, -162)
        left:Destroy()
        right:Destroy()
        ceiling:Destroy()
        task.wait(0.2)
    end
"#,
        1600,
    );
}

#[test]
fn a_four_stud_step_is_hopped_inside_a_tile_and_climbed_at_its_edge() {
    scene(
        PRELUDE,
        r#"
    for _, case in ipairs({ { x = 328, top = 100 }, { x = 320, top = 102 } }) do
        local x = case.x
        local floor = box(x, 99.5, 40, 60, 1, 30)
        local step = box(x - 2, 101, 40, 4, 2, 30)
        task.wait()
        local p = service:CreatePath({ AgentRadius = 1, AgentHeight = 5, WaypointSpacing = math.huge })
        local points = route(p, Vector3.new(x - 14, 100, 40), Vector3.new(x + 14, 100, 40))
        assert_actions(points, { "W", "W", "J", "W" })
        assert(points[3].Position.Y == case.top, x .. " " .. tostring(points[3].Position))
        floor:Destroy()
        step:Destroy()
        task.wait()
    end
"#,
        800,
    );
}
