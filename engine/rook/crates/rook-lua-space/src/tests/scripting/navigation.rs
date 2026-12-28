use crate::space_area::SPACE;
use crate::tests::*;

const SCENE: &str = r#"
    local function box(x, y, z, sx, sy, sz)
        local p = Instance.new("Part")
        p.Size = Vector3.new(sx, sy, sz)
        p.Position = Vector3.new(x, y, z)
        p.Anchored = true
        p.Parent = workspace
        return p
    end
    local service = game:GetService("PathfindingService")
    local start, goal = Vector3.new(-15, 40, 0), Vector3.new(15, 40, 0)
    local path = service:CreatePath({AgentCanJump = false, WaypointSpacing = 4})
    local function floor()
        return box(0, 39.5, 0, 80, 1, 80)
    end
    local function route(p, a, b, spacing, label)
        p:ComputeAsync(a, b)
        assert(p.Status == Enum.PathStatus.Success)
        local points = p:GetWaypoints()
        assert(points[1].Position == Vector3.new(a.X, math.ceil(a.Y), a.Z))
        assert(points[#points].Position == Vector3.new(b.X, math.ceil(b.Y), b.Z))
        for i, wp in points do
            assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == (label or "Plastic"))
            if i > 1 then
                local d = (wp.Position - points[i - 1].Position).Magnitude
                assert(d > 0 and d <= (spacing or 4) + 0.001)
            end
        end
        return points
    end
    local function assertRoute(points, expected)
        assert(#points == #expected, "count " .. #points)
        for i, wp in ipairs(points) do
            local p = wp.Position
            local found = string.format("%.4f,%.4f,%.4f", p.X, p.Y, p.Z)
            assert(found == expected[i], i .. " position " .. found)
            assert(wp.Action == Enum.PathWaypointAction.Walk, i .. " action")
        end
    end
    local function walkAround(p, a, b, walls)
        for _, pair in ipairs({{a,b},{b,a}}) do
            p:ComputeAsync(pair[1], pair[2])
            assert(p.Status == Enum.PathStatus.Success)
            local points = p:GetWaypoints()
            assert(#points >= 3)
            for j, endpoint in ipairs({points[1].Position, points[#points].Position}) do
                local projected = false
                for _, wall in ipairs(walls) do
                    local input = wall.CFrame:PointToObjectSpace(pair[j])
                    local output = wall.CFrame:PointToObjectSpace(endpoint)
                    local x, z = wall.Size.X / 2, wall.Size.Z / 2
                    if math.abs(input.X) <= x and math.abs(input.Z) <= z then
                        local distance = math.max(math.abs(output.X) - x, math.abs(output.Z) - z)
                        projected = projected or (distance >= -0.001 and distance <= 0.75)
                    end
                end
                assert(projected)
            end
            for i, wp in ipairs(points) do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic")
                assert(wp.Position.Y == math.ceil(a.Y))
                if i > 1 then
                    local prev = points[i-1].Position
                    local length = (wp.Position - prev).Magnitude
                    assert(length > 0 and length <= 4.001)
                    for _, wall in ipairs(walls) do
                        local u = wall.CFrame:PointToObjectSpace(prev)
                        local v = wall.CFrame:PointToObjectSpace(wp.Position)
                        local mid, half = (u + v) / 2, (v - u) / 2
                        local x, z = wall.Size.X / 2 - 0.001, wall.Size.Z / 2 - 0.001
                        assert(math.abs(mid.X) >= x + math.abs(half.X)
                            or math.abs(mid.Z) >= z + math.abs(half.Z)
                            or math.abs(mid.X * half.Z - mid.Z * half.X)
                                >= x * math.abs(half.Z) + z * math.abs(half.X))
                    end
                end
            end
        end
    end
    local function assertDrop(points, topY, groundY, z, id)
        assert(#points == 7, id .. " count=" .. #points)
        for i, x in ipairs({157, 157, 153, 149, 145, 141, 140}) do
            local wp = points[i]
            local expected = Vector3.new(x, i <= 2 and topY or groundY, z)
            assert((wp.Position - expected).Magnitude <= 0.001, id .. " position " .. i)
            local action = i == 3 and Enum.PathWaypointAction.Jump or Enum.PathWaypointAction.Walk
            assert(wp.Action == action, id .. " action " .. i)
            assert(wp.Label == (i == 3 and "Jump" or "Plastic"), id .. " label " .. i)
        end
    end
    local function noPath(p, a, b)
        p:ComputeAsync(a, b)
        assert(p.Status == Enum.PathStatus.NoPath and #p:GetWaypoints() == 0)
    end
    local function listen(p)
        local events = {}
        p.Blocked:Connect(function(i) table.insert(events, "B" .. i) end)
        p.Unblocked:Connect(function(i) table.insert(events, "U" .. i) end)
        return events
    end
"#;

#[track_caller]
fn scene_for(script: &str, frames: u32) {
    expect(
        &format!("{SCENE}\n{script}\nprint('done')"),
        frames,
        &["done"],
    );
}

#[track_caller]
fn scene(script: &str) {
    scene_for(script, 80);
}

#[test]
fn an_open_route_is_a_straight_line() {
    scene(
        r#"
        floor()
        local a, b = Vector3.new(-15, 40, 1), Vector3.new(15, 40, 1)
        for _, p in {path, service:CreatePath()} do
            local points = route(p, a, b)
            assert(#points > 2)
            for i, wp in points do
                assert(wp.Position.Y == 40 and wp.Position.Z == 1)
                if i > 1 then assert(wp.Position.X > points[i - 1].Position.X) end
            end
        end
    "#,
    );
}

#[test]
fn a_path_detours_around_a_wall() {
    scene(
        r#"
        floor()
        box(0, 44, 0, 2, 8, 40)
        local points = route(path, start, goal)
        assertRoute(points, {
            "-15.0000,40.0000,0.0000", "-12.8828,40.0000,-3.3937", "-10.7656,40.0000,-6.7875",
            "-8.6483,40.0000,-10.1812", "-6.5311,40.0000,-13.5749", "-4.4139,40.0000,-16.9686",
            "-2.2967,40.0000,-20.3624", "-1.6927,40.0000,-21.3305", "1.6927,40.0000,-21.3305",
            "3.8099,40.0000,-17.9367", "5.9272,40.0000,-14.5430", "8.0444,40.0000,-11.1493",
            "10.1616,40.0000,-7.7556", "12.2788,40.0000,-4.3618", "14.3960,40.0000,-0.9681",
            "15.0000,40.0000,0.0000",
        })
        assert(path:CheckOcclusionAsync(1) == -1)
    "#,
    );
}

#[test]
fn an_enclosed_start_is_no_path() {
    scene(
        r#"
        floor()
        for _, sign in {-1, 1} do
            box(-15, 44, sign * 5, 12, 8, 1)
            box(-15 + sign * 6, 44, 0, 1, 8, 12)
        end
        noPath(path, start, goal)
    "#,
    );
}

#[test]
fn gap_and_unsupported_ascent_are_not_walkable() {
    scene(
        r#"
        box(-15, 39.5, 0, 10, 1, 10)
        local other = box(15, 39.5, 0, 10, 1, 10)
        noPath(path, start, goal)
        other.Position += Vector3.new(0, 30, 0)
        noPath(path, start, Vector3.new(15, 70, 0))
        -- Even on continuous ground, a goal in midair is unreachable.
        floor()
        noPath(path, start, Vector3.new(15, 70, 0))
    "#,
    );
}

#[test]
fn recomputation_updates_the_path() {
    scene(
        r#"
        floor()
        route(path, start, goal)
        local block = box(-15, 44, 0, 4, 8, 4)
        noPath(path, start, goal)
        block.Position = Vector3.new(15, 44, 0)
        noPath(path, start, goal)
        block:Destroy()
        route(path, goal, start)
        assert(path:CheckOcclusionAsync(1) == -1)
    "#,
    );
}

#[test]
fn a_three_stud_opening_admits_both_radii_below_the_height_limit() {
    scene(
        r#"
        floor()
        for _, sign in {-1, 1} do box(0, 44, sign * 21.5, 2, 8, 40) end
        local small = service:CreatePath({AgentRadius = 1, AgentHeight = 3})
        local opening = {
            "-15.0000,40.0000,0.0000", "-11.0022,40.0000,0.1333", "-7.0044,40.0000,0.2665",
            "-3.0067,40.0000,0.3998", "0.0000,40.0000,0.5000", "3.9978,40.0000,0.3667",
            "7.9956,40.0000,0.2335", "11.9933,40.0000,0.1002", "15.0000,40.0000,0.0000",
        }
        assertRoute(route(small, start, goal), opening)
        assertRoute(route(path, start, goal), opening)
        box(0, 45, 0, 2, 2, 5)
        noPath(service:CreatePath({AgentRadius = 1, AgentHeight = 5}), start, goal)
        box(15, 43, 0, 2, 1, 2)
        noPath(small, start, goal)
    "#,
    );
}

#[test]
fn material_costs_survive_route_simplification() {
    scene(
        r#"
        floor()
        local snow = box(0, 39.75, 0, 10, 1, 16)
        snow.Material = Enum.Material.Snow
        for _, cost in {100, math.huge} do
            local p = service:CreatePath({Costs = {Snow = cost}})
            p:ComputeAsync(start, goal)
            assert(p.Status == Enum.PathStatus.Success)
            local points = p:GetWaypoints()
            for i = 2, #points do
                local a, b = points[i-1].Position, points[i].Position
                if a.X <= 0 and b.X > 0 then
                    assert(math.abs(a:Lerp(b, -a.X / (b.X - a.X)).Z) >= 8)
                end
            end
        end
    "#,
    );
}

#[test]
fn find_path_and_legacy_entry_points() {
    scene(
        r#"
        floor()
        assert(service:ComputeRawPathAsync(start, goal, 513).Status == Enum.PathStatus.Success)
        for _, p in {
            service:FindPathAsync(start, goal),
            service:ComputeRawPathAsync(start, goal, 100),
            service:ComputeSmoothPathAsync(start, goal, 100)
        } do
            assert(p.ClassName == "Path" and p.Status == Enum.PathStatus.Success)
            local points, waypoints = p:GetPointCoordinates(), p:GetWaypoints()
            assert(#points == #waypoints and points[1] == start and points[#points] == goal)
            for i, pos in points do assert(pos == waypoints[i].Position) end
        end
    "#,
    );
}

#[test]
fn occlusion_checks_continuous_segments_and_validates_start() {
    scene(
        r#"
        local empty = service:CreatePath()
        assert(empty:CheckOcclusionAsync(0) == -1)
        assert(empty:CheckOcclusionAsync(1) == -1)
        box(0, 40, 0, 80, 1, 80)
        local a, b = Vector3.new(-15, 40.5, 0), Vector3.new(15, 40.5, 0)
        local p = service:CreatePath({AgentRadius = 1, WaypointSpacing = math.huge})
        assert(#route(p, a, b, math.huge) == 2)
        local wall = box(0, 44, 0, 0.2, 8, 2)
        assert(p:CheckOcclusionAsync(1) == -1)
        local fresh = service:CreatePath({AgentRadius = 1, WaypointSpacing = math.huge})
        fresh:ComputeAsync(a, b)
        assert(p:CheckOcclusionAsync(1) == 2)
        for _, bad in {-1, 0, 3} do
            local ok, err = pcall(function()
                p:CheckOcclusionAsync(bad)
            end)
            assert(not ok and tostring(err) == "Start point value is invalid", tostring(err))
        end
        local ok, err = pcall(function()
            p:CheckOcclusionAsync()
        end)
        assert(not ok and tostring(err) == "Argument 1 missing or nil", tostring(err))
        assert(p:CheckOcclusionAsync("1") == 2)
        wall:Destroy()
        task.wait()
        assert(p:CheckOcclusionAsync(1) == 2)
        fresh:ComputeAsync(a, b)
        assert(p:CheckOcclusionAsync(1) == -1)
    "#,
    );
}

#[test]
fn retained_path_occlusion_reports_the_blocked_segment_destination() {
    scene(
        r#"
        floor()
        box(512, 39.5, 0, 60, 1, 60)
        local p = service:CreatePath()
        local a, b = Vector3.new(-10, 40, 0), Vector3.new(10, 40, 0)
        assert(#route(p, a, b) == 7)
        assert(p:CheckOcclusionAsync(1) == -1)
        local wall = box(0, 46, 0, 2, 12, 26)
        assert(p:CheckOcclusionAsync(1) == -1)
        task.wait(0.25)
        assert(p:CheckOcclusionAsync(1) == -1)
        local offset = Vector3.new(512, 0, 0)
        local far = service:CreatePath()
        far:ComputeAsync(a + offset, b + offset)
        assert(far.Status == Enum.PathStatus.Success)
        assert(p:CheckOcclusionAsync(1) == -1)
        local fresh = service:CreatePath()
        fresh:ComputeAsync(a, b)
        local maxZ = 0
        for _, wp in fresh:GetWaypoints() do maxZ = math.max(maxZ, math.abs(wp.Position.Z)) end
        assert(fresh.Status == Enum.PathStatus.Success and maxZ >= 13)
        assert(p:CheckOcclusionAsync(1) == 4)
        wall:Destroy()
        task.wait(0.25)
        assert(p:CheckOcclusionAsync(1) == 4)
        far:ComputeAsync(a + offset, b + offset)
        assert(p:CheckOcclusionAsync(1) == 4)
        fresh:ComputeAsync(a, b)
        assert(p:CheckOcclusionAsync(1) == -1)
    "#,
    );
}

#[test]
fn moving_obstacles_fire_once_in_order_without_polling() {
    scene(
        r#"
        floor()
        route(path, start, goal)
        local events = listen(path)
        local wall = box(-15, 44, 0, 2, 8, 2)
        task.wait(0.5)
        assert(table.concat(events, ",") == "")
        assert(path:CheckOcclusionAsync(1) == 1)
        local fresh = service:CreatePath()
        fresh:ComputeAsync(start, goal)
        assert(table.concat(events, ",") == "")
        wall.Name = "Renamed"
        task.wait()
        assert(path:CheckOcclusionAsync(1) == 1 and path:CheckOcclusionAsync(3) == -1)
        wall.Position = Vector3.new(-15, 44, 20)
        task.wait()
        assert(table.concat(events, ",") == "U1,U2")
        assert(path:CheckOcclusionAsync(1) == -1)
        task.wait()
        assert(#events == 2)
        wall.Position = Vector3.new(-15, 44, 0)
        task.wait()
        assert(table.concat(events, ",") == "U1,U2,B1,B2")
    "#,
    );
}

#[test]
fn middle_segment_events_survive_changes_and_cleanup() {
    scene(
        r#"
        box(0, 40, 0, 80, 1, 80)
        local a, b = Vector3.new(-15, 40.5, 0), Vector3.new(15, 40.5, 0)
        local p = service:CreatePath({AgentRadius = 1, WaypointSpacing = math.huge})
        route(p, a, b, math.huge)
        local events = listen(p)
        local wall = box(0, 44, 0, 0.2, 8, 2)
        task.wait()
        assert(#events == 0 and p:CheckOcclusionAsync(1) == -1)
        local fresh = service:CreatePath({AgentRadius = 1, WaypointSpacing = math.huge})
        fresh:ComputeAsync(a, b)
        assert(table.concat(events, ",") == "B2")
        wall.CanCollide = false
        task.wait()
        wall.CanCollide = true
        task.wait()
        wall:Destroy()
        task.wait()
        assert(table.concat(events, ",") == "B2,U2,B2,U2")
        p:Destroy()
        box(0, 44, 0, 1, 8, 2)
        task.wait()
        assert(#events == 4)
    "#,
    );
}

#[test]
fn a_path_to_the_same_point_has_no_route() {
    scene(
        r#"
        floor()
        noPath(path, start, start)
    "#,
    );
}

#[test]
fn create_path_agent_parameters_and_pathwaypoint_new() {
    scene(
        r#"
        assert(path.ClassName == "Path" and path.Status == Enum.PathStatus.NoPath)
        local wp = PathWaypoint.new(start, Enum.PathWaypointAction.Jump, "Ledge")
        assert(wp.Position == start and wp.Action == Enum.PathWaypointAction.Jump and wp.Label == "Ledge")
        local walk = PathWaypoint.new(goal)
        assert(walk.Action == Enum.PathWaypointAction.Walk and walk.Label == "")
    "#,
    );
}

#[test]
fn invalid_inputs_and_tiny_spacing_are_bounded() {
    scene(
        r#"
        floor()
        for _, bad in {0/0, -math.huge} do
            assert(not pcall(function() service:CreatePath({WaypointSpacing = bad}) end))
        end
        assert(not pcall(function() service:CreatePath({AgentRadius = math.huge}) end))
        assert(not pcall(function() service:CreatePath({AgentHeight = 0/0}) end))
        assert(not pcall(function() service:CreatePath({Costs = {Snow = -1}}) end))
        assert(not pcall(function() path:ComputeAsync(start, Vector3.new(0/0, 40, 0)) end))
        noPath(service:CreatePath({WaypointSpacing = 1e-20}), start, goal)
        noPath(path, start, Vector3.new(3000, 40, 0))
        route(path, start, goal)
    "#,
    );
}

#[test]
fn a_walk_from_a_waypoint_counts_the_cell_ahead_of_it() {
    scene_for(
        r#"
        floor()
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(Vector3.new(-9, 40, 0.5), Vector3.new(11, 40, 0.5))
        listen(p)
        assert(p:GetWaypoints()[2].Position.X == -5)
        task.wait(0.5)
        for x, next in {[-4.5] = 3, [-5.5] = -1} do
            local pole = box(x, 44, 0.85, 0.05, 8, 0.05)
            task.wait(0.5)
            assert(p:CheckOcclusionAsync(1) == 2)
            assert(p:CheckOcclusionAsync(2) == next)
            pole:Destroy()
            task.wait(0.5)
        end
    "#,
        200,
    );
}

#[test]
fn compute_and_check_yield_to_other_tasks() {
    scene(
        r#"
        floor()
        local returned = false
        task.spawn(function()
            path:ComputeAsync(start, goal)
            returned = true
        end)
        assert(not returned)
        task.wait()
        assert(returned)
        returned = false
        task.spawn(function()
            assert(path:CheckOcclusionAsync(1) == -1)
            returned = true
        end)
        assert(not returned)
        task.wait()
        assert(returned)
    "#,
    );
}

#[test]
fn an_obstacle_away_from_a_diagonal_does_not_occlude_it() {
    scene(
        r#"
        local ground = floor()
        local p = service:CreatePath({WaypointSpacing = math.huge})
        local a, b = Vector3.new(-15, 40, -15), Vector3.new(15, 40, 15)
        assert(#route(p, a, b, math.huge) == 2)
        box(10, 44, -10, 5, 8, 5)
        assert(p:CheckOcclusionAsync(1) == -1)
        ground:Destroy()
        local fresh = service:CreatePath({WaypointSpacing = math.huge})
        fresh:ComputeAsync(a, b)
        assert(p:CheckOcclusionAsync(1) == 1)
    "#,
    );
}

#[test]
fn a_handler_can_replace_the_path_during_a_block_notification() {
    scene(
        r#"
        floor()
        route(path, start, goal)
        local events = {}
        path.Blocked:Connect(function(i)
            table.insert(events, i)
            path:ComputeAsync(Vector3.new(5, 40, 0), goal)
        end)
        local wall = box(-15, 44, 0, 2, 8, 2)
        task.wait(0.5)
        assert(#events == 0 and path:CheckOcclusionAsync(1) == 1)
        local fresh = service:CreatePath()
        fresh:ComputeAsync(start, goal)
        assert(#events == 0)
        wall.Position = Vector3.new(-15, 44, 20)
        task.wait()
        assert(path:CheckOcclusionAsync(1) == -1)
        wall.Position = Vector3.new(-15, 44, 0)
        task.wait()
        assert(#events == 1 and events[1] == 1)
        task.wait()
        task.wait()
        assert(path:CheckOcclusionAsync(1) == -1)
    "#,
    );
}

#[test]
fn detached_paths_retire_only_when_no_longer_referenced() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let collect = || {
        for _ in 0..3 {
            rt.lua().gc_collect().unwrap();
            let end = rt.world().dom.journal().end();
            rt.trim_journal(end);
        }
    };
    rt.run_source(
        "Script",
        r#"
        local service = game:GetService("PathfindingService")
        service:CreatePath()
        shared.object = Instance.new("ObjectValue")
        shared.object.Value = service:CreatePath()
        shared.listener = service:CreatePath().Blocked:Connect(function() end)
    "#,
        None,
    )
    .unwrap();
    assert_eq!(rt.world().area[SPACE].navigation.ids().count(), 3);
    collect();
    assert_eq!(rt.world().area[SPACE].navigation.ids().count(), 2);
    rt.run_source(
        "Script",
        r#"
        shared.object.Value = nil
        shared.listener:Disconnect()
    "#,
        None,
    )
    .unwrap();
    collect();
    assert_eq!(rt.world().area[SPACE].navigation.ids().count(), 0);
    assert!(rt.take_log().is_empty());
}

#[test]
fn rotated_floor_projects_unsupported_endpoints_to_its_edges() {
    scene(
        r#"
        local bridge = box(0, 39.5, 0, 60, 1, 8)
        bridge.CFrame = CFrame.new(0, 39.5, 0) * CFrame.Angles(0, math.pi/4, 0)
        path:ComputeAsync(start, goal)
        assert(path.Status == Enum.PathStatus.Success)
        assertRoute(path:GetWaypoints(), {
            "-11.0000,40.0000,4.0000", "-9.7163,40.0000,5.4729", "-6.2312,40.0000,3.5098",
            "-2.7460,40.0000,1.5468", "0.7391,40.0000,-0.4163", "4.2243,40.0000,-2.3794",
            "7.7094,40.0000,-4.3425", "9.7163,40.0000,-5.4729", "11.0000,40.0000,-4.0000",
        })
        local a, b = Vector3.new(-15, 40, 15), Vector3.new(15, 40, -15)
        route(path, a, b)
        bridge.CFrame = CFrame.new(0, 39.5, 0)
        local fresh = service:CreatePath()
        fresh:ComputeAsync(a, b)
        assert(path:CheckOcclusionAsync(1) == 1)
    "#,
    );
}

#[test]
fn coplanar_tiles_support_a_route_until_a_gap_opens() {
    scene(
        r#"
        box(-10, 39.5, 0, 20, 1, 24)
        local right = box(10, 39.5, 0, 20, 1, 24)
        route(path, start, goal)
        local events = listen(path)
        local fresh = service:CreatePath()
        fresh:ComputeAsync(start, goal)
        assert(#events == 0)
        right.Position += Vector3.new(0.1, 0, 0)
        task.wait()
        assert(path:CheckOcclusionAsync(1) == -1 and #events == 0)
        fresh:ComputeAsync(start, goal)
        assert(path:CheckOcclusionAsync(1) == -1 and #events == 0)
        right.Position -= Vector3.new(0.1, 0, 0)
        task.wait()
        right.Position += Vector3.new(0.1, 0, 0)
        task.wait()
        assert(path:CheckOcclusionAsync(1) == -1 and #events == 0)
        route(path, start, goal)
        right.Position = Vector3.new(11, 39.5, 0)
        task.wait()
        assert(path:CheckOcclusionAsync(1) == -1 and #events == 0)
        fresh:ComputeAsync(start, goal)
        local blocked = path:CheckOcclusionAsync(1)
        assert(blocked > 0 and #events == 0)
        right.Position -= Vector3.new(1, 0, 0)
        task.wait()
        assert(events[1] == "U" .. blocked)
        right.Position += Vector3.new(1, 0, 0)
        task.wait()
        assert(events[#events] == "B" .. blocked)
        noPath(path, start, goal)
    "#,
    );
}

#[test]
fn connected_path_waits_for_overlapping_recompute_before_blocking() {
    scene_for(
        r#"
        box(0, 40, 0, 80, 1, 80)
        local a, b = Vector3.new(-10, 40.5, 0), Vector3.new(10, 40.5, 0)
        local p = service:CreatePath()
        p:ComputeAsync(a, b)
        assert(p.Status == Enum.PathStatus.Success and #p:GetWaypoints() == 6)
        assert(p:CheckOcclusionAsync(1) == -1)
        local events = listen(p)
        local fresh = service:CreatePath()
        fresh:ComputeAsync(a, b)
        task.wait(0.5)
        local wall = box(0, 46.5, 0, 2, 12, 26)
        assert(p:CheckOcclusionAsync(1) == -1)
        task.wait(1)
        assert(p:CheckOcclusionAsync(1) == -1 and #events == 0)
        task.wait(2)
        assert(p:CheckOcclusionAsync(1) == -1 and #events == 0)
        fresh:ComputeAsync(a, b)
        local maxZ = 0
        for _, wp in fresh:GetWaypoints() do maxZ = math.max(maxZ, math.abs(wp.Position.Z)) end
        assert(fresh.Status == Enum.PathStatus.Success and maxZ >= 13)
        assert(p:CheckOcclusionAsync(1) == 4)
        task.wait(0.25)
        assert(p:CheckOcclusionAsync(1) == 4)
        wall:Destroy()
        task.wait(1)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "B4,U4")
        fresh:ComputeAsync(a, b)
        assert(p:CheckOcclusionAsync(1) == -1)
        task.wait(0.25)
        assert(table.concat(events, ",") == "B4,U4")
        local replacement = box(0, 46.5, 0, 2, 12, 26)
        task.wait()
        assert(p:CheckOcclusionAsync(1) == 4)
        replacement.CanCollide = false
        task.wait()
        assert(p:CheckOcclusionAsync(1) == -1)
        replacement.CanCollide = true
        task.wait()
        assert(p:CheckOcclusionAsync(1) == 4)
        assert(table.concat(events, ",") == "B4,U4,B4,U4,B4")
    "#,
        420,
    );
}

#[test]
fn listeners_before_computation_still_wait_for_overlapping_recompute() {
    scene_for(
        r#"
        box(0, 40, 0, 80, 1, 80)
        local a, b = Vector3.new(-10, 40.5, 0), Vector3.new(10, 40.5, 0)
        local p = service:CreatePath()
        local events = listen(p)
        p:ComputeAsync(a, b)
        assert(p.Status == Enum.PathStatus.Success and #p:GetWaypoints() == 6)
        local wall = box(0, 46.5, 0, 2, 12, 26)
        assert(p:CheckOcclusionAsync(1) == -1)
        task.wait(1)
        assert(p:CheckOcclusionAsync(1) == -1 and #events == 0)
        local fresh = service:CreatePath()
        fresh:ComputeAsync(a, b)
        assert(p:CheckOcclusionAsync(1) == 4)
        wall:Destroy()
        task.wait(1)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "B4,U4")
    "#,
        240,
    );
}

#[test]
fn create_path_dictionary_arguments_use_measured_cast_errors() {
    scene(
        r#"
        local function error_of(fn)
            local ok, err = pcall(fn)
            assert(not ok, "expected an error")
            return tostring(err)
        end
        assert(error_of(function() service:CreatePath("bad") end) == "Unable to cast string to Dictionary")
        assert(error_of(function() service:CreatePath(5) end) == "Unable to cast double to Dictionary")
        assert(error_of(function() service:CreatePath(true) end) == "Unable to cast bool to Dictionary")
        assert(error_of(function() service:CreatePath({Costs = "bad"}) end) == "Unable to cast string to Dictionary")
        assert(error_of(function() service:CreatePath({Costs = {[1] = 2}}) end) == "Unable to cast Array to Dictionary")
        assert(error_of(function() service:CreatePath({UnknownKey = 1, [1] = "x"}) end) == "Unable to cast Array to Dictionary")
        local default = service:CreatePath()
        assert(default.ClassName == "Path" and default.Status == Enum.PathStatus.NoPath)
        assert(service:CreatePath(nil).ClassName == "Path")
        assert(service:CreatePath({[3] = 1}).ClassName == "Path")
        assert(service:CreatePath({UnknownKey = 1}).ClassName == "Path")
        assert(service:CreatePath({Costs = {Snow = 2}}).ClassName == "Path")
        assert(service:CreatePath({WaypointSpacing = math.huge}).ClassName == "Path")
    "#,
    );
}

#[test]
fn path_endpoint_arguments_use_measured_vector3_cast_errors() {
    scene(
        r#"
        floor()
        local function error_of(fn)
            local ok, err = pcall(fn)
            assert(not ok, "expected an error")
            return tostring(err)
        end
        assert(error_of(function() service:ComputeRawPathAsync(start, goal, "bad") end) == "Unable to cast string to float")
        assert(error_of(function() service:ComputeSmoothPathAsync(false, goal) end) == "Unable to cast bool to Vector3")
        local cast = "Unable to cast string to Vector3"
        assert(error_of(function() path:ComputeAsync("x", goal) end) == cast)
        assert(error_of(function() path:ComputeAsync(start, "x") end) == cast)
        assert(error_of(function() service:FindPathAsync("x", goal) end) == cast)
        assert(error_of(function() service:FindPathAsync(start, "x") end) == cast)
        assert(error_of(function() service:ComputeRawPathAsync("x", goal, 100) end) == cast)
        assert(error_of(function() service:ComputeRawPathAsync(start, "x", 100) end) == cast)
        assert(error_of(function() service:ComputeSmoothPathAsync("x", goal, 100) end) == cast)
        assert(error_of(function() service:ComputeSmoothPathAsync(start, "x", 100) end) == cast)
        assert(error_of(function() path:ComputeAsync() end) == "Argument 1 missing or nil")
        assert(error_of(function() path:ComputeAsync(start, nil) end) == "Argument 2 missing or nil")
        assert(error_of(function() service:FindPathAsync() end) == "Argument 1 missing or nil")
        assert(error_of(function() service:FindPathAsync(start, nil) end) == "Argument 2 missing or nil")
        assert(error_of(function() service:ComputeRawPathAsync(start, goal) end) == "Argument 3 missing or nil")
        assert(error_of(function() service:ComputeSmoothPathAsync(start, goal) end) == "Argument 3 missing or nil")
        route(path, start, goal)
        path:ComputeAsync(start, goal, "extra")
        assert(path.Status == Enum.PathStatus.Success)
        local found = service:FindPathAsync(start, goal)
        assert(found.Status == Enum.PathStatus.Success)
        assert(found:GetWaypoints()[1].Position == start)
        assert(found:GetWaypoints()[#found:GetWaypoints()].Position == goal)
        for _, distance in {0, 100, 512, 513, -1} do
            for _, method in {"ComputeRawPathAsync", "ComputeSmoothPathAsync"} do
                local legacy = service[method](service, start, goal, distance)
                assert(legacy.Status == Enum.PathStatus.Success)
                local points = legacy:GetWaypoints()
                assert(points[1].Position == start and points[#points].Position == goal)
            end
        end
    "#,
    );
}

#[test]
fn waypoint_heights_use_the_ceiling_of_fractional_and_integral_support_tops() {
    scene_for(
        r#"
        local p = service:CreatePath({WaypointSpacing = 8})
        local heights = {
            1999, 1999.1, 1999.5, 1999.9, 2000, 2000.01,
            2000.25, 2000.5, 2000.75, 2000.99, 2001, 2001.01,
            2001.5, 2002, 2002.25,
        }
        for _, top in heights do
            local floor = box(0, top - 0.5, 0, 60, 1, 60)
            task.wait()
            local a, b = Vector3.new(-10, top, 0), Vector3.new(10, top, 0)
            p:ComputeAsync(a, b)
            assert(p.Status == Enum.PathStatus.Success)
            local waypoints = p:GetWaypoints()
            local coordinates = p:GetPointCoordinates()
            assert(#waypoints > 1 and #coordinates == #waypoints)
            local expected = math.ceil(top)
            for i, wp in waypoints do
                assert(wp.Position.Y == expected, tostring(top) .. " -> " .. tostring(wp.Position.Y))
                assert(wp.Position == coordinates[i])
                assert(wp.Label == "Plastic")
            end
            floor:Destroy()
        end
    "#,
        240,
    );
}

#[test]
fn waypoint_labels_use_the_selected_support_material() {
    scene(
        r#"
        local floor = box(0, 39.5, 0, 80, 1, 80)
        local p = service:CreatePath({WaypointSpacing = 8})
        for _, mat in {
            Enum.Material.Plastic,
            Enum.Material.Wood,
            Enum.Material.Concrete,
            Enum.Material.Grass,
        } do
            floor.Material = mat
            task.wait()
            route(p, start, goal, 8, mat.Name)
            local waypoints = p:GetWaypoints()
            local coordinates = p:GetPointCoordinates()
            for i, wp in waypoints do
                assert(wp.Label == mat.Name, mat.Name .. " -> " .. wp.Label)
                assert(wp.Position.Y == 40)
                assert(wp.Position == coordinates[i])
            end
        end
    "#,
    );
}

#[test]
fn waypoint_labels_follow_each_waypoints_selected_support() {
    scene(
        r#"
        local left = box(-20, 39.5, 0, 40, 1, 40)
        left.Material = Enum.Material.Wood
        local right = box(20, 39.5, 0, 40, 1, 40)
        right.Material = Enum.Material.Grass
        local p = service:CreatePath({WaypointSpacing = 10})
        p:ComputeAsync(goal, start)
        assert(p.Status == Enum.PathStatus.Success)
        local waypoints = p:GetWaypoints()
        assert(#waypoints == 4)
        for _, wp in waypoints do
            local expected = wp.Position.X < 0 and "Wood" or "Grass"
            assert(wp.Label == expected, tostring(wp.Position.X) .. " -> " .. wp.Label)
        end
    "#,
    );
}

#[test]
fn fractional_support_keeps_internal_waypoint_heights_for_occlusion() {
    scene(
        r#"
        box(0, 1999.75, 0, 60, 1, 60)
        local p = service:CreatePath({WaypointSpacing = math.huge})
        local a, b = Vector3.new(-10, 2000.25, 0), Vector3.new(10, 2000.25, 0)
        p:ComputeAsync(a, b)
        assert(p.Status == Enum.PathStatus.Success)
        local waypoints = p:GetWaypoints()
        assert(#waypoints == 2 and waypoints[1].Position.Y == 2001)
        local events = listen(p)
        local wall = box(0, 2004.25, 0, 0.2, 8, 2)
        local fresh = service:CreatePath({WaypointSpacing = math.huge})
        fresh:ComputeAsync(a, b)
        assert(table.concat(events, ",") == "B2")
        assert(p:CheckOcclusionAsync(1) == 2)
        wall:Destroy()
        task.wait()
        assert(p:CheckOcclusionAsync(1) == -1)
    "#,
    );
}

#[test]
fn boundary_portals_follow_translated_axes_and_height_parity() {
    scene_for(
        r#"
        local f = box(0, 39.5, 0, 60, 1, 60)
        local p = service:CreatePath()
        local function place(cx, cz, top)
            f.CFrame = CFrame.new(cx, top - 0.5, cz)
            task.wait()
        end
        local function compute(a, b)
            p:ComputeAsync(a, b)
            assert(p.Status == Enum.PathStatus.Success)
            local points = p:GetWaypoints()
            assert(points[1].Position == Vector3.new(a.X, math.ceil(a.Y), a.Z))
            assert(points[#points].Position == Vector3.new(b.X, math.ceil(b.Y), b.Z))
            for i, wp in points do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic")
                if i > 1 then
                    local d = (wp.Position - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= 4.001)
                end
            end
            return points
        end
        local function straight(points, a, b)
            for _, wp in points do
                if a.Z == b.Z then
                    assert(math.abs(wp.Position.Z - a.Z) <= 0.001)
                else
                    assert(math.abs(wp.Position.X - a.X) <= 0.001)
                end
            end
        end
        local function has(points, x, y, z)
            for _, wp in points do
                local q = wp.Position
                if math.abs(q.X - x) <= 0.001 and math.abs(q.Y - y) <= 0.001 and math.abs(q.Z - z) <= 0.001 then
                    return true
                end
            end
            return false
        end
        local function pair(cx, cz, top)
            local y = math.ceil(top)
            local frac = top ~= math.floor(top)
            local a = Vector3.new(cx - 10, top, cz)
            local b = Vector3.new(cx + 10, top, cz)
            local c = Vector3.new(cx, top, cz - 10)
            local d = Vector3.new(cx, top, cz + 10)
            local points = compute(a, b)
            if frac then straight(points, a, b) else assert(has(points, cx, y, cz + 1.5)) end
            points = compute(b, a)
            if frac then assert(has(points, cx, y, cz - 1.5)) else straight(points, a, b) end
            points = compute(c, d)
            if frac then assert(has(points, cx - 1.5, y, cz)) else straight(points, c, d) end
            points = compute(d, c)
            if frac then straight(points, c, d) else assert(has(points, cx + 1.5, y, cz)) end
        end
        for _, center in ipairs({{64, 64}, {-64, 64}, {-128, -128}}) do
            for _, top in ipairs({2000.25, 2001}) do
                place(center[1], center[2], top)
                pair(center[1], center[2], top)
            end
        end
    "#,
        180,
    );
}

#[test]
fn boundary_portals_follow_height_parity_cycle() {
    scene_for(
        r#"
        local f = box(0, 39.5, 0, 60, 1, 60)
        local p = service:CreatePath()
        local function compute(a, b)
            p:ComputeAsync(a, b)
            assert(p.Status == Enum.PathStatus.Success)
            local points = p:GetWaypoints()
            assert(points[1].Position == Vector3.new(a.X, math.ceil(a.Y), a.Z))
            assert(points[#points].Position == Vector3.new(b.X, math.ceil(b.Y), b.Z))
            for i, wp in points do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic")
                if i > 1 then
                    local d = (wp.Position - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= 4.001)
                end
            end
            return points
        end
        local function has(points, x, y, z)
            for _, wp in points do
                local q = wp.Position
                if math.abs(q.X - x) <= 0.001 and math.abs(q.Y - y) <= 0.001 and math.abs(q.Z - z) <= 0.001 then
                    return true
                end
            end
            return false
        end
        for _, top in ipairs({2001, 1999, 1999.25, 2000, 2000.25, 2001.25, 2002, 2002.25}) do
            f.CFrame = CFrame.new(128, top - 0.5, 128)
            task.wait()
            local y = math.ceil(top)
            local frac = top ~= math.floor(top)
            local a, b = Vector3.new(118, top, 128), Vector3.new(138, top, 128)
            local points = compute(a, b)
            if frac then
                for _, wp in points do assert(math.abs(wp.Position.Z - 128) <= 0.001) end
            else
                assert(has(points, 128, y, 129.5))
            end
            points = compute(b, a)
            if frac then
                assert(has(points, 128, y, 126.5))
            else
                for _, wp in points do assert(math.abs(wp.Position.Z - 128) <= 0.001) end
            end
        end
    "#,
        160,
    );
}

#[test]
fn off_grid_routes_stay_straight_and_shifted_floors_keep_portals() {
    scene_for(
        r#"
        local f = box(0, 39.5, 0, 60, 1, 60)
        local p = service:CreatePath()
        local p8 = service:CreatePath({WaypointSpacing = 8})
        local function place(cx, cz, top)
            f.CFrame = CFrame.new(cx, top - 0.5, cz)
            task.wait()
        end
        local function compute(path, a, b, spacing)
            path:ComputeAsync(a, b)
            assert(path.Status == Enum.PathStatus.Success)
            local points = path:GetWaypoints()
            assert(points[1].Position == Vector3.new(a.X, math.ceil(a.Y), a.Z))
            assert(points[#points].Position == Vector3.new(b.X, math.ceil(b.Y), b.Z))
            for i, wp in points do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic")
                if i > 1 then
                    local d = (wp.Position - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= (spacing or 4) + 0.001)
                end
            end
            return points
        end
        local function straight(points, a, b)
            for _, wp in points do
                if a.Z == b.Z then
                    assert(math.abs(wp.Position.Z - a.Z) <= 0.001)
                else
                    assert(math.abs(wp.Position.X - a.X) <= 0.001)
                end
            end
        end
        local function has(points, x, y, z)
            for _, wp in points do
                local q = wp.Position
                if math.abs(q.X - x) <= 0.001 and math.abs(q.Y - y) <= 0.001 and math.abs(q.Z - z) <= 0.001 then
                    return true
                end
            end
            return false
        end
        local top, y = 2000.25, 2001
        place(0, 0, top)
        for _, offset in ipairs({0.25, 0.5, 0.75}) do
            local a, b = Vector3.new(-10, top, offset), Vector3.new(10, top, offset)
            straight(compute(p, a, b), a, b)
            straight(compute(p, b, a), a, b)
        end
        place(12, 8, top)
        local a, b = Vector3.new(2, top, 8), Vector3.new(22, top, 8)
        straight(compute(p, a, b), a, b)
        straight(compute(p, b, a), a, b)
        local c, d = Vector3.new(12, top, -2), Vector3.new(12, top, 18)
        straight(compute(p, c, d), c, d)
        straight(compute(p, d, c), c, d)
        place(74.5, 70.5, top)
        local s, e = Vector3.new(54, top, 64), Vector3.new(74, top, 64)
        straight(compute(p, s, e), s, e)
        assert(has(compute(p, e, s), 64, y, 62.5))
        place(64, 64, top)
        local off, far = Vector3.new(84, top, 64), Vector3.new(54, top, 64)
        local points = compute(p, off, far)
        assert(#points == 10 and has(points, 64, y, 62.5))
        place(0, 0, top)
        points = compute(p, Vector3.new(10, top, 0), Vector3.new(-10, top, 0))
        assert(#points == 7 and has(points, 0, y, -1.5))
        points = compute(p8, Vector3.new(10, top, 0), Vector3.new(-10, top, 0), 8)
        assert(#points == 5 and has(points, 0, y, -1.5))
    "#,
        180,
    );
}

#[test]
fn a_wall_beside_the_portal_keeps_the_portal_route() {
    scene_for(
        r#"
        box(0, 1999.75, 0, 60, 1, 60)
        local p = service:CreatePath()
        local top = 2000.25
        local function compute(a, b)
            p:ComputeAsync(a, b)
            assert(p.Status == Enum.PathStatus.Success)
            local points = p:GetWaypoints()
            assert(points[1].Position == Vector3.new(a.X, math.ceil(a.Y), a.Z))
            assert(points[#points].Position == Vector3.new(b.X, math.ceil(b.Y), b.Z))
            for i, wp in points do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic")
                if i > 1 then
                    local d = (wp.Position - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= 4.001)
                end
            end
            return points
        end
        local function has(points, x, y, z)
            for _, wp in points do
                local q = wp.Position
                if math.abs(q.X - x) <= 0.001 and math.abs(q.Y - y) <= 0.001 and math.abs(q.Z - z) <= 0.001 then
                    return true
                end
            end
            return false
        end
        local a, b = Vector3.new(10, top, 0), Vector3.new(-10, top, 0)
        local points = compute(a, b)
        assert(#points == 7 and has(points, 0, 2001, -1.5))
        local wall = box(0, top + 4, -4, 4, 8, 2)
        points = compute(a, b)
        assertRoute(points, {
            "10.0000,2001.0000,0.0000", "6.0443,2001.0000,-0.5934", "2.0885,2001.0000,-1.1867",
            "0.0000,2001.0000,-1.5000", "-3.9557,2001.0000,-0.9066", "-7.9115,2001.0000,-0.3133",
            "-10.0000,2001.0000,0.0000",
        })
        wall:Destroy()
        task.wait()
        assert(#compute(a, b) == 7)
        local blocker = box(0, top + 4, 0, 2, 8, 26)
        points = compute(a, b)
        local maxZ = 0
        for _, wp in points do maxZ = math.max(maxZ, math.abs(wp.Position.Z)) end
        assert(maxZ >= 13)
        blocker:Destroy()
        task.wait()
        points = compute(a, b)
        assert(#points == 7 and has(points, 0, 2001, -1.5))
    "#,
        160,
    );
}

#[test]
fn portal_radius_scope_and_occlusion_follow_the_candidate_route() {
    scene_for(
        r#"
        box(0, 1999.75, 0, 60, 1, 60)
        local top = 2000.25
        local a, b = Vector3.new(10, top, 0), Vector3.new(-10, top, 0)
        local p = service:CreatePath()
        local function compute(path)
            path:ComputeAsync(a, b)
            assert(path.Status == Enum.PathStatus.Success)
            local points = path:GetWaypoints()
            assert(points[1].Position == Vector3.new(a.X, math.ceil(a.Y), a.Z))
            assert(points[#points].Position == Vector3.new(b.X, math.ceil(b.Y), b.Z))
            for i, wp in points do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic")
                if i > 1 then
                    local d = (wp.Position - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= 4.001)
                end
            end
            return points
        end
        local function has(points, x, y, z)
            for _, wp in points do
                local q = wp.Position
                if math.abs(q.X - x) <= 0.001 and math.abs(q.Y - y) <= 0.001 and math.abs(q.Z - z) <= 0.001 then
                    return true
                end
            end
            return false
        end
        local points = compute(p)
        assert(#points == 7 and has(points, 0, 2001, -1.5))
        for _, case in ipairs({{1, 1.5}, {2, 2.5}, {3, 3.5}, {4, 4.5}}) do
            local other = service:CreatePath({AgentRadius = case[1]})
            points = compute(other)
            assert(#points == 7 and has(points, 0, 2001, -case[2]))
        end
        local events = listen(p)
        local wall = box(-5, top + 4, -0.75, 0.2, 8, 2)
        local fresh = service:CreatePath()
        fresh:ComputeAsync(a, b)
        assert(table.concat(events, ",") == "B6", table.concat(events, ","))
        assert(p:CheckOcclusionAsync(1) == 6)
        wall:Destroy()
        task.wait()
        assert(p:CheckOcclusionAsync(1) == -1)
    "#,
        180,
    );
}

#[test]
fn query_direction_controls_portal_parity_at_each_endpoint_height() {
    scene_for(
        r#"
        local p = service:CreatePath()
        local function compute(a, b, displayY)
            p:ComputeAsync(a, b)
            assert(p.Status == Enum.PathStatus.Success)
            local points = p:GetWaypoints()
            assert(points[1].Position == Vector3.new(a.X, displayY, a.Z))
            assert(points[#points].Position == Vector3.new(b.X, displayY, b.Z))
            for i, wp in points do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic")
                if i > 1 then
                    local d = (wp.Position - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= 4.001)
                end
            end
            return points
        end
        local function has(points, x, y, z)
            for _, wp in points do
                local q = wp.Position
                if math.abs(q.X - x) <= 0.001 and math.abs(q.Y - y) <= 0.001 and math.abs(q.Z - z) <= 0.001 then
                    return true
                end
            end
            return false
        end
        local function straight(points, z)
            for _, wp in points do assert(math.abs(wp.Position.Z - z) <= 0.001) end
        end
        local f = box(0, 1999.75, 0, 60, 1, 60)
        local a, b = Vector3.new(-10, 2000, 0), Vector3.new(10, 2000, 0)
        straight(compute(a, b, 2001), 0)
        local points = compute(b, a, 2001)
        assert(has(points, 0, 2001, -1.5))
        f.CFrame = CFrame.new(0, 2000.5, 0)
        task.wait()
        a, b = Vector3.new(-10, 2000.75, 0), Vector3.new(10, 2000.75, 0)
        straight(compute(a, b, 2001), 0)
        points = compute(b, a, 2001)
        assert(has(points, 0, 2001, -1.5))
        f.CFrame = CFrame.new(64, -0.75, 64)
        task.wait()
        a, b = Vector3.new(54, -0.25, 64), Vector3.new(74, -0.25, 64)
        straight(compute(a, b, 0), 64)
        points = compute(b, a, 0)
        assert(has(points, 64, 0, 62.5))
    "#,
        120,
    );
}

#[test]
fn elevation_controls_project_to_common_flat_support_with_six_waypoints() {
    scene_for(
        r#"
        box(160, 1999.75, 160, 60, 1, 60)
        local p = service:CreatePath({AgentRadius = 2})
        local function check(id, sx, fx, startOffset, finishOffset)
            local a = Vector3.new(sx, 2000.25 + startOffset, 160)
            local b = Vector3.new(fx, 2000.25 + finishOffset, 160)
            p:ComputeAsync(a, b)
            assert(p.Status == Enum.PathStatus.Success, id .. " status")
            local points = p:GetWaypoints()
            assert(#points == 6, id .. " count=" .. #points)
            assert(points[1].Position == Vector3.new(sx, 2001, 160), id .. " first")
            assert(points[6].Position == Vector3.new(fx, 2001, 160), id .. " last")
            for i, wp in points do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic")
                if i > 1 then
                    local d = (wp.Position - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= 4.001, id .. " spacing")
                end
            end
        end
        for _, offset in ipairs({-0.5, -0.25, 0, 0.25, 0.5, 0.75, 1}) do
            local tag = string.format("%.2f", offset)
            check("equal" .. tag .. "-fwd", 150, 170, offset, offset)
            check("equal" .. tag .. "-rev", 170, 150, offset, offset)
        end
        for _, offset in ipairs({0.25, 0.5, 0.75, 1}) do
            local tag = string.format("%.2f", offset)
            check("start" .. tag .. "-fwd", 150, 170, offset, 0)
            check("finish" .. tag .. "-fwd", 150, 170, 0, offset)
            check("start" .. tag .. "-rev", 170, 150, offset, 0)
            check("finish" .. tag .. "-rev", 170, 150, 0, offset)
        end
    "#,
        240,
    );
}

#[test]
fn elevation_projection_follows_the_measured_bound_strictly() {
    scene_for(
        r#"
        box(160, 1999.75, 160, 60, 1, 60)
        local p = service:CreatePath({AgentRadius = 2})
        local function check(id, startOffset, finishOffset, success)
            local a = Vector3.new(150, 2000.25 + startOffset, 160)
            local b = Vector3.new(170, 2000.25 + finishOffset, 160)
            p:ComputeAsync(a, b)
            if success then
                assert(p.Status == Enum.PathStatus.Success, id .. " status")
                local points = p:GetWaypoints()
                assert(#points == 6, id .. " count=" .. #points)
                for _, wp in points do assert(wp.Position.Y == 2001) end
            else
                assert(p.Status == Enum.PathStatus.NoPath, id .. " status")
                assert(#p:GetWaypoints() == 0, id .. " count")
            end
        end
        check("equal-negative-64", -64, -64, true)
        check("equal-negative-64.25", -64.25, -64.25, false)
        check("equal-positive-65.5", 65.5, 65.5, true)
        check("equal-positive-65.75", 65.75, 65.75, false)
        check("mixed-start-64", 64, 0, true)
        check("mixed-finish-64", 0, 64, true)
        check("mixed-start-128", 128, 0, false)
        check("mixed-finish-128", 0, 128, false)
    "#,
        120,
    );
}

#[test]
fn elevation_projection_uses_the_nearest_floor_in_a_stack() {
    scene(
        r#"
        box(0, 39.5, 0, 80, 1, 80)
        box(0, 59.5, 0, 80, 1, 80)
        local p = service:CreatePath({AgentRadius = 2})
        for _, y in ipairs({40, 60}) do
            p:ComputeAsync(Vector3.new(-10, y, 1), Vector3.new(10, y, 1))
            assert(p.Status == Enum.PathStatus.Success)
            local points = p:GetWaypoints()
            assert(#points == 6)
            for _, wp in points do assert(wp.Position.Y == y) end
        end
    "#,
    );
}

#[test]
fn unsupported_ascent_and_obstruction_survive_flat_support_projection() {
    scene(
        r#"
        local p = service:CreatePath({AgentRadius = 2})
        local raised = box(15, 69.5, 0, 10, 1, 10)
        box(-15, 39.5, 0, 10, 1, 10)
        p:ComputeAsync(Vector3.new(-15, 40, 0), Vector3.new(15, 70, 0))
        assert(p.Status == Enum.PathStatus.NoPath and #p:GetWaypoints() == 0)
        box(0, 39.5, 0, 80, 1, 80)
        p:ComputeAsync(Vector3.new(-15, 40, 0), Vector3.new(15, 70, 0))
        assert(p.Status == Enum.PathStatus.NoPath and #p:GetWaypoints() == 0)
        raised:Destroy()
        local long = box(0, 44, 0, 2, 8, 100)
        for _, offset in ipairs({0, 0.75, 32, -0.5}) do
            local y = 40 + offset
            p:ComputeAsync(Vector3.new(-15, y, 0), Vector3.new(15, y, 0))
            assert(p.Status == Enum.PathStatus.NoPath and #p:GetWaypoints() == 0)
        end
        long:Destroy()
        box(0, 44, 0, 2, 8, 40)
        for _, offset in ipairs({0.75, 32}) do
            local y = 40 + offset
            p:ComputeAsync(Vector3.new(-15, y, 0), Vector3.new(15, y, 0))
            assert(p.Status == Enum.PathStatus.Success)
            local points = p:GetWaypoints()
            assert(#points > 2)
            assertRoute(points, {
                "-15.0000,40.0000,0.0000", "-12.9979,40.0000,3.4629", "-10.9957,40.0000,6.9257",
                "-8.9936,40.0000,10.3886", "-6.9915,40.0000,13.8515", "-4.9893,40.0000,17.3144",
                "-2.9872,40.0000,20.7772", "-2.1545,40.0000,22.2174", "1.8455,40.0000,22.2174",
                "2.1545,40.0000,22.2174", "4.1567,40.0000,18.7546", "6.1588,40.0000,15.2917",
                "8.1609,40.0000,11.8288", "10.1630,40.0000,8.3660", "12.1652,40.0000,4.9031",
                "14.1673,40.0000,1.4402", "15.0000,40.0000,0.0000",
            })
        end
    "#,
    );
}

#[test]
fn raised_routes_keep_internal_geometry_on_the_floor_for_occlusion() {
    scene_for(
        r#"
        box(0, 1999.75, 0, 60, 1, 60)
        local p = service:CreatePath({AgentRadius = 2})
        local a, b = Vector3.new(-10, 2001.25, 0), Vector3.new(10, 2001.25, 0)
        p:ComputeAsync(a, b)
        assert(p.Status == Enum.PathStatus.Success)
        for _, wp in p:GetWaypoints() do assert(wp.Position.Y == 2001) end
        local events = listen(p)
        local wall = box(0, 2000.65, 0, 0.2, 0.7, 2)
        local fresh = service:CreatePath({AgentRadius = 2})
        fresh:ComputeAsync(a, b)
        assert(table.concat(events, ",") == "B4", table.concat(events, ","))
        assert(p:CheckOcclusionAsync(1) == 4)
        wall:Destroy()
        task.wait()
        assert(p:CheckOcclusionAsync(1) == -1)
    "#,
        120,
    );
}

#[test]
fn raised_equal_height_portals_keep_the_original_query_y_direction() {
    scene_for(
        r#"
        box(192, 1999.75, 192, 60, 1, 60)
        local p = service:CreatePath({AgentRadius = 2})
        local function has(points, x, y, z)
            for _, wp in points do
                local q = wp.Position
                if math.abs(q.X - x) <= 0.001 and math.abs(q.Y - y) <= 0.001 and math.abs(q.Z - z) <= 0.001 then
                    return true
                end
            end
            return false
        end
        local a, b = Vector3.new(182, 2001.25, 192), Vector3.new(202, 2001.25, 192)
        p:ComputeAsync(a, b)
        assert(p.Status == Enum.PathStatus.Success)
        local points = p:GetWaypoints()
        assert(#points == 6)
        for _, wp in points do assert(math.abs(wp.Position.Z - 192) <= 0.001 and wp.Position.Y == 2001) end
        p:ComputeAsync(b, a)
        assert(p.Status == Enum.PathStatus.Success)
        points = p:GetWaypoints()
        assert(#points == 7 and has(points, 192, 2001, 189.5))
        local c, d = Vector3.new(182, 2001, 192), Vector3.new(202, 2001, 192)
        p:ComputeAsync(c, d)
        assert(p.Status == Enum.PathStatus.Success)
        points = p:GetWaypoints()
        assert(#points == 7 and has(points, 192, 2001, 194.5))
        p:ComputeAsync(d, c)
        assert(p.Status == Enum.PathStatus.Success)
        points = p:GetWaypoints()
        assert(#points == 6)
        for _, wp in points do assert(math.abs(wp.Position.Z - 192) <= 0.001) end
    "#,
        160,
    );
}

#[test]
fn fractional_floor_headroom_selects_lower_or_nearest_clear_higher_floor() {
    scene_for(
        r#"
        local floor = box(160, 1999.75, 160, 300, 1, 300)
        local slab = box(160, 2003.75, 160, 300, 1, 300)
        local heights = {
            {label = "default", value = nil},
            {label = "3.000", value = 3},
            {label = "5.000", value = 5},
            {label = "7.000", value = 7},
        }
        local cases = {
            {3, {2005, 2005, 2005, 2005}},
            {4, {2006, 2001, 2006, 2006}},
            {4.5, {2006, 2001, 2006, 2006}},
            {5, {2007, 2001, 2007, 2007}},
            {5.5, {2007, 2001, 2007, 2007}},
            {6, {2001, 2001, 2001, 2008}},
            {8, {2001, 2001, 2001, 2001}},
        }
        local queryY = floor.Position.Y + 0.5 + 0.25
        local function check(path, a, b, y)
            path:ComputeAsync(a, b)
            assert(path.Status == Enum.PathStatus.Success, tostring(a.X) .. "->" .. tostring(b.X) .. " y=" .. tostring(y))
            local points = path:GetWaypoints()
            assert(#points == 6)
            assert(points[1].Position == Vector3.new(a.X, y, a.Z))
            assert(points[6].Position == Vector3.new(b.X, y, b.Z))
            for i, wp in ipairs(points) do
                assert(wp.Position.Y == y)
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic")
                if i > 1 then
                    local d = (wp.Position - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= 4.001)
                end
            end
        end
        for _, case in ipairs(cases) do
            local clearance = case[1]
            slab.CFrame = CFrame.new(160, floor.Position.Y + 1 + clearance, 160)
            task.wait(0.25)
            for i, height in ipairs(heights) do
                local options = {AgentRadius = 2}
                if height.value then options.AgentHeight = height.value end
                local p = service:CreatePath(options)
                local a, b = Vector3.new(150, queryY, 160), Vector3.new(170, queryY, 160)
                check(p, a, b, case[2][i])
                check(p, b, a, case[2][i])
                p:Destroy()
            end
        end
    "#,
        320,
    );
}

#[test]
fn integral_floor_headroom_uses_the_rounded_clearance_boundary() {
    scene_for(
        r#"
        local slab = box(160, 2003.75, 160, 300, 1, 300)
        local floor = box(160, 1999.5, 160, 300, 1, 300)
        local heights = {
            {label = "default", value = nil},
            {label = "3.000", value = 3},
            {label = "5.000", value = 5},
            {label = "7.000", value = 7},
        }
        local cases = {
            {3, {2004, 2000, 2004, 2004}},
            {4, {2005, 2000, 2005, 2005}},
            {4.5, {2006, 2000, 2006, 2006}},
            {5, {2000, 2000, 2000, 2006}},
            {5.5, {2000, 2000, 2000, 2007}},
            {6, {2000, 2000, 2000, 2007}},
            {8, {2000, 2000, 2000, 2000}},
        }
        local queryY = floor.Position.Y + 0.5 + 0.25
        local function check(path, a, b, y)
            path:ComputeAsync(a, b)
            assert(path.Status == Enum.PathStatus.Success, tostring(a.X) .. "->" .. tostring(b.X) .. " y=" .. tostring(y))
            local points = path:GetWaypoints()
            assert(#points == 6)
            assert(points[1].Position == Vector3.new(a.X, y, a.Z))
            assert(points[6].Position == Vector3.new(b.X, y, b.Z))
            for i, wp in ipairs(points) do
                assert(wp.Position.Y == y)
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic")
                if i > 1 then
                    local d = (wp.Position - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= 4.001)
                end
            end
        end
        for _, case in ipairs(cases) do
            local clearance = case[1]
            slab.CFrame = CFrame.new(160, floor.Position.Y + 1 + clearance, 160)
            task.wait(0.25)
            for i, height in ipairs(heights) do
                local options = {AgentRadius = 2}
                if height.value then options.AgentHeight = height.value end
                local p = service:CreatePath(options)
                local a, b = Vector3.new(150, queryY, 160), Vector3.new(170, queryY, 160)
                check(p, a, b, case[2][i])
                check(p, b, a, case[2][i])
                p:Destroy()
            end
        end
    "#,
        320,
    );
}

#[test]
fn headroom_selection_isolates_endpoints_and_projects_onto_wide_blocks() {
    scene_for(
        r#"
        local floor = box(160, 1999.75, 160, 300, 1, 300)
        local slab = box(150, 2006.25, 160, 20, 1, 20)
        local p = service:CreatePath({AgentRadius = 2, AgentHeight = 5})
        local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
        local function noPath(x, y)
            p:ComputeAsync(x, y)
            assert(p.Status == Enum.PathStatus.NoPath and #p:GetWaypoints() == 0)
        end
        task.wait(0.25)
        noPath(a, b)
        noPath(b, a)
        slab.CFrame = CFrame.new(170, 2006.25, 160)
        task.wait(0.25)
        noPath(a, b)
        noPath(b, a)
        slab.CFrame = CFrame.new(160, 2006.25, 160)
        slab.Size = Vector3.new(300, 1, 300)
        task.wait(0.25)
        for _, pair in ipairs({{a, b}, {b, a}}) do
            p:ComputeAsync(pair[1], pair[2])
            assert(p.Status == Enum.PathStatus.Success)
            local points = p:GetWaypoints()
            assert(#points == 6)
            assert(points[1].Position == Vector3.new(pair[1].X, 2007, 160))
            assert(points[6].Position == Vector3.new(pair[2].X, 2007, 160))
            for _, wp in points do assert(wp.Position.Y == 2007) end
        end
        slab:Destroy()
        local wall = box(160, 2004.25, 160, 60, 8, 60)
        task.wait(0.25)
        for _, pair in ipairs({{a, b}, {b, a}}) do
            p:ComputeAsync(pair[1], pair[2])
            local points = p:GetWaypoints()
            assert(p.Status == Enum.PathStatus.Success and #points == 6)
            for _, wp in points do assert(wp.Position.Y == 2009) end
        end
        local events = listen(p)
        local other = service:CreatePath({AgentRadius = 2, AgentHeight = 5})
        other:ComputeAsync(a, b)
        assert(other.Status == Enum.PathStatus.Success and #other:GetWaypoints() == 6)
        assert(table.concat(events, ",") == "")
    "#,
        200,
    );
}

#[test]
fn translated_floor_open_controls_keep_directional_endpoints() {
    scene_for(
        r#"
        local cx, cz, blockZ = 160, 160, 160.5
        local function at(points, i, x, y, z)
            local p = points[i].Position
            return math.abs(p.X - x) <= 0.001 and math.abs(p.Y - y) <= 0.001 and math.abs(p.Z - z) <= 0.001
        end
        local function where(wp)
            local p = wp.Position
            return string.format("%.3f,%.3f,%.3f", p.X, p.Y, p.Z)
        end
        for _, top in ipairs({2000, 2000.25}) do
            local floor = box(cx, top - 0.5, cz, 60, 1, 60)
            task.wait(0.25)
            for _, height in ipairs({3, 5, 7}) do
                for _, offset in ipairs({0.25, 2}) do
                    local p = service:CreatePath({AgentRadius = 2, AgentHeight = height})
                    local y = math.ceil(top)
                    local inside = Vector3.new(157, top + offset, blockZ)
                    local outside = Vector3.new(140, top + offset, blockZ)
                    local id = string.format("f%.2f-a%d-q%.2f-h0.00", top, height, offset)
                    for _, dir in ipairs({{"in", outside, inside}, {"out", inside, outside}}) do
                        p:ComputeAsync(dir[2], dir[3])
                        local tag = id .. "-" .. dir[1]
                        assert(p.Status == Enum.PathStatus.Success, tag .. " status=" .. tostring(p.Status))
                        local points = p:GetWaypoints()
                        assert(#points == 6, tag .. " count=" .. #points)
                        assert(at(points, 1, dir[2].X, y, blockZ), tag .. " first=" .. where(points[1]))
                        assert(at(points, #points, dir[3].X, y, blockZ), tag .. " last=" .. where(points[#points]))
                        for _, wp in points do
                            assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", tag .. " action")
                            assert(math.abs(wp.Position.Y - y) <= 0.001 and math.abs(wp.Position.Z - blockZ) <= 0.001, tag .. " wp=" .. where(wp))
                        end
                    end
                    p:Destroy()
                end
            end
            floor:Destroy()
            task.wait(0.25)
        end
    "#,
        180,
    );
}

#[test]
fn translated_blockers_keep_directional_status_and_endpoint_heights() {
    scene_for(
        r#"
        local cx, cz, blockZ = 160, 160, 160.5
        for _, top in ipairs({2000, 2000.25}) do
            local floor = box(cx, top - 0.5, cz, 60, 1, 60)
            task.wait(0.25)
            for _, blockHeight in ipairs({7, 7.75, 8}) do
                if not (top == 2000.25 and blockHeight == 8) then
                    local blocker = box(cx, top + blockHeight / 2, cz, 8, blockHeight, 8)
                    task.wait(0.25)
                    local topY = math.ceil(top + blockHeight)
                    local groundY = math.ceil(top)
                    for _, height in ipairs({3, 5, 7}) do
                        for _, offset in ipairs({0.25, 2}) do
                            local p = service:CreatePath({AgentRadius = 2, AgentHeight = height})
                            local queryY = top + offset
                            local inside = Vector3.new(157, queryY, blockZ)
                            local outside = Vector3.new(140, queryY, blockZ)
                            local id = string.format("f%.2f-a%d-q%.2f-h%.2f", top, height, offset, blockHeight)
                            p:ComputeAsync(outside, inside)
                            assert(p.Status == Enum.PathStatus.NoPath, id .. "-in status=" .. tostring(p.Status))
                            local none = p:GetWaypoints()
                            assert(#none == 0, id .. "-in count=" .. #none)
                            p:ComputeAsync(inside, outside)
                            assert(p.Status == Enum.PathStatus.Success, id .. "-out status=" .. tostring(p.Status))
                            local points = p:GetWaypoints()
                            assertDrop(points, topY, groundY, blockZ, id)
                            p:Destroy()
                        end
                    end
                    blocker:Destroy()
                    task.wait(0.25)
                end
            end
            floor:Destroy()
            task.wait(0.25)
        end
    "#,
        480,
    );
}

#[test]
fn fractional_floor_eight_stud_blocker_separates_query_heights() {
    scene_for(
        r#"
        local cx, cz, blockZ = 160, 160, 160.5
        local top, blockHeight = 2000.25, 8
        local floor = box(cx, top - 0.5, cz, 60, 1, 60)
        local blocker = box(cx, top + blockHeight / 2, cz, 8, blockHeight, 8)
        task.wait(0.25)
        local function at(points, i, x, y, z)
            local p = points[i].Position
            return math.abs(p.X - x) <= 0.001 and math.abs(p.Y - y) <= 0.001 and math.abs(p.Z - z) <= 0.001
        end
        local function where(wp)
            local p = wp.Position
            return string.format("%.3f,%.3f,%.3f", p.X, p.Y, p.Z)
        end
        for _, height in ipairs({3, 5, 7}) do
            local p = service:CreatePath({AgentRadius = 2, AgentHeight = height})
            local outer = Vector3.new(140, top + 0.25, blockZ)
            local inside = Vector3.new(157, top + 0.25, blockZ)
            for _, dir in ipairs({{"in", outer, inside, 140, 156}, {"out", inside, outer, 156, 140}}) do
                local id = string.format("f%.2f-a%d-q0.25-h8.00-%s", top, height, dir[1])
                p:ComputeAsync(dir[2], dir[3])
                assert(p.Status == Enum.PathStatus.Success, id .. " status=" .. tostring(p.Status))
                local points = p:GetWaypoints()
                assert(#points == 5, id .. " count=" .. #points)
                assert(at(points, 1, dir[4], 2001, blockZ), id .. " first=" .. where(points[1]))
                assert(at(points, #points, dir[5], 2001, blockZ), id .. " last=" .. where(points[#points]))
                for i, wp in points do
                    local x = dir[4] + (dir[5] - dir[4]) * (i - 1) / 4
                    assert(math.abs(wp.Position.X - x) <= 0.001, id .. " spacing " .. i)
                    assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action")
                    assert(math.abs(wp.Position.Y - 2001) <= 0.001 and math.abs(wp.Position.Z - blockZ) <= 0.001, id .. " wp=" .. where(wp))
                end
            end
            local deepInside = Vector3.new(157, top + 2, blockZ)
            local deepOutside = Vector3.new(140, top + 2, blockZ)
            local idIn = string.format("f%.2f-a%d-q2.00-h8.00-in", top, height)
            p:ComputeAsync(deepOutside, deepInside)
            assert(p.Status == Enum.PathStatus.NoPath, idIn .. " status=" .. tostring(p.Status))
            local none = p:GetWaypoints()
            assert(#none == 0, idIn .. " count=" .. #none)
            local idOut = string.format("f%.2f-a%d-q2.00-h8.00-out", top, height)
            p:ComputeAsync(deepInside, deepOutside)
            assert(p.Status == Enum.PathStatus.Success, idOut .. " status=" .. tostring(p.Status))
            local points = p:GetWaypoints()
            assertDrop(points, 2009, 2001, blockZ, idOut)
            p:Destroy()
        end
    "#,
        180,
    );
}

#[test]
fn overlapping_blocks_project_onto_distinct_exposed_outer_faces() {
    scene_for(
        r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(160, floorTop - 0.5, 160, 60, 1, 60)
        box(155, floorTop + 20, 160, 12, 40, 12)
        box(165, floorTop + 20, 160, 12, 40, 12)
        local p = service:CreatePath({AgentRadius = 2})
        local function check(a, b, firstX, lastX)
            p:ComputeAsync(a, b)
            assert(p.Status == Enum.PathStatus.Success, tostring(p.Status))
            local points = p:GetWaypoints()
            assert(#points == 12, "count " .. #points)
            local first = points[1].Position
            local last = points[#points].Position
            assert(math.abs(first.X - firstX) <= 0.002 and math.abs(first.Y - 2001) <= 0.002 and math.abs(first.Z - 160) <= 0.002, tostring(first))
            assert(math.abs(last.X - lastX) <= 0.002 and math.abs(last.Y - 2001) <= 0.002 and math.abs(last.Z - 160) <= 0.002, tostring(last))
            for i, wp in ipairs(points) do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", i .. " action")
                local q = wp.Position
                assert(math.abs(q.Y - 2001) <= 0.002, i .. " y=" .. q.Y)
                if i > 1 then
                    local d = (q - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= 4.002, i .. " spacing " .. d)
                end
                if i > 1 and i < #points then
                    local dx = math.max(149 - q.X, 0, q.X - 171)
                    local dz = math.max(154 - q.Z, 0, q.Z - 166)
                    assert(math.sqrt(dx * dx + dz * dz) >= 0.1, i .. " clearance " .. tostring(q))
                end
            end
        end
        local a, b = Vector3.new(151, queryY, 160), Vector3.new(169, queryY, 160)
        check(a, b, 149, 171)
        check(b, a, 171, 149)
    "#,
        180,
    );
}

#[test]
fn translated_overlapping_blocks_keep_exposed_face_projection() {
    scene_for(
        r#"
        local cases = {
            {160, 160, 2000.25},
            {12, 20, 10.25},
            {-300, 72, 2000.25},
            {416, -296, 100.25},
        }
        for _, case in ipairs(cases) do
            local cx, cz, floorTop = case[1], case[2], case[3]
            local queryY = floorTop + 0.25
            local groundY = math.ceil(floorTop)
            local floor = box(cx, floorTop - 0.5, cz, 100, 1, 100)
            local first = box(cx - 5, floorTop + 20, cz, 12, 40, 12)
            local second = box(cx + 5, floorTop + 20, cz, 12, 40, 12)
            task.wait(0.25)
            local p = service:CreatePath({AgentRadius = 2})
            local startPoint = Vector3.new(cx - 9, queryY, cz)
            local finishPoint = Vector3.new(cx + 9, queryY, cz)
            local function check(a, b, firstX, lastX)
                p:ComputeAsync(a, b)
                assert(p.Status == Enum.PathStatus.Success, tostring(p.Status))
                local points = p:GetWaypoints()
                assert(#points == 12, "count " .. #points)
                local firstWp = points[1].Position
                local lastWp = points[#points].Position
                assert(math.abs(firstWp.X - (cx + firstX)) <= 0.002 and math.abs(firstWp.Y - groundY) <= 0.002 and math.abs(firstWp.Z - cz) <= 0.002, tostring(firstWp))
                assert(math.abs(lastWp.X - (cx + lastX)) <= 0.002 and math.abs(lastWp.Y - groundY) <= 0.002 and math.abs(lastWp.Z - cz) <= 0.002, tostring(lastWp))
                for i, wp in ipairs(points) do
                    assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", i .. " action")
                    local q = wp.Position
                    if i > 1 then
                        local d = (q - points[i - 1].Position).Magnitude
                        assert(d > 0 and d <= 4.002, i .. " spacing " .. d)
                    end
                    if i > 1 and i < #points then
                        local dx = math.max((cx - 11) - q.X, 0, q.X - (cx + 11))
                        local dz = math.max((cz - 6) - q.Z, 0, q.Z - (cz + 6))
                        assert(math.sqrt(dx * dx + dz * dz) >= 0.1, i .. " clearance " .. tostring(q))
                    end
                end
            end
            check(startPoint, finishPoint, -11, 11)
            check(finishPoint, startPoint, 11, -11)
            p:Destroy()
            first:Destroy()
            second:Destroy()
            floor:Destroy()
            task.wait(0.25)
        end
    "#,
        480,
    );
}

#[test]
fn overlapping_blocks_project_ambiguous_and_hidden_interiors_in_both_directions() {
    scene_for(
        r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(160, floorTop - 0.5, 160, 60, 1, 60)
        local first = box(155, floorTop + 20, 160, 12, 40, 12)
        local second = box(165, floorTop + 20, 160, 12, 40, 12)
        local p = service:CreatePath({AgentRadius = 2})
        local function near(a, b)
            return math.abs(a - b) <= 0.002
        end
        local function check(a, b, firstX, firstZ, lastX, lastZ)
            p:ComputeAsync(a, b)
            assert(p.Status == Enum.PathStatus.Success, tostring(p.Status))
            local points = p:GetWaypoints()
            assert(#points == 7, "count " .. #points)
            local firstPoint = points[1].Position
            local lastPoint = points[#points].Position
            assert(near(firstPoint.X, firstX) and near(firstPoint.Y, 2001) and near(firstPoint.Z, firstZ), tostring(firstPoint))
            assert(near(lastPoint.X, lastX) and near(lastPoint.Y, 2001) and near(lastPoint.Z, lastZ), tostring(lastPoint))
            for i, wp in ipairs(points) do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", i .. " action")
                local q = wp.Position
                assert(near(q.Y, 2001), i .. " y=" .. q.Y)
                if i > 1 then
                    local d = (q - points[i - 1].Position).Magnitude
                    assert(d > 0 and d <= 4.002, i .. " spacing " .. d)
                end
                if i > 1 and i < #points then
                    local dx = math.max(149 - q.X, 0, q.X - 171)
                    local dz = math.max(154 - q.Z, 0, q.Z - 166)
                    assert(math.sqrt(dx * dx + dz * dz) >= 0.1, i .. " clearance " .. tostring(q))
                end
            end
        end
        local a, b = Vector3.new(160, queryY, 160), Vector3.new(169, queryY, 160)
        check(a, b, 160, 166, 171, 160)
        check(b, a, 171, 160, 160, 166)
        local c, d = Vector3.new(158.5, queryY, 160), Vector3.new(169, queryY, 160)
        check(c, d, 158.5, 166, 171, 160)
        check(d, c, 171, 160, 158.5, 166)
        first:Destroy()
        second:Destroy()
    "#,
        180,
    );
}

#[test]
fn shared_coplanar_faces_route_directly_in_both_directions() {
    scene_for(
        r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local function near(a, b)
            return math.abs(a - b) <= 0.002
        end
        local function assert_points(points, first, last)
            assert(#points == 2, "count " .. #points)
            local a, b = points[1], points[2]
            assert(near(a.Position.X, first[1]) and near(a.Position.Y, 2001) and near(a.Position.Z, first[2]), tostring(a.Position))
            assert(near(b.Position.X, last[1]) and near(b.Position.Y, 2001) and near(b.Position.Z, last[2]), tostring(b.Position))
            for i, wp in ipairs(points) do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", i .. " action")
            end
        end
        box(160, floorTop - 0.5, 160, 60, 1, 60)
        box(155, floorTop + 20, 160, 12, 40, 12)
        box(155, floorTop + 20, 167, 12, 40, 18)
        local p = service:CreatePath({AgentRadius = 2})
        local a, b = Vector3.new(149.5, queryY, 155), Vector3.new(149.5, queryY, 171)
        for _, reverse in ipairs({false, true}) do
            p:ComputeAsync(reverse and b or a, reverse and a or b)
            assert(p.Status == Enum.PathStatus.Success, tostring(p.Status))
            local points = p:GetWaypoints()
            if reverse then
                assert_points(points, {149, 171}, {149, 155})
            else
                assert_points(points, {149, 155}, {149, 171})
            end
        end
    "#,
        180,
    );
}

#[test]
fn same_face_route_spans_waypoint_spacing_with_two_points() {
    scene_for(
        r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local function near(a, b)
            return math.abs(a - b) <= 0.002
        end
        local function assert_points(points, first, last)
            assert(#points == 2, "count " .. #points)
            local a, b = points[1], points[2]
            assert(near(a.Position.X, first[1]) and near(a.Position.Y, 2001) and near(a.Position.Z, first[2]), tostring(a.Position))
            assert(near(b.Position.X, last[1]) and near(b.Position.Y, 2001) and near(b.Position.Z, last[2]), tostring(b.Position))
            for i, wp in ipairs(points) do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", i .. " action")
            end
        end
        box(160, floorTop - 0.5, 160, 60, 1, 60)
        box(160, floorTop + 20, 160, 16, 40, 16)
        local p = service:CreatePath({AgentRadius = 2})
        local a, b = Vector3.new(154, queryY, 156), Vector3.new(154, queryY, 164)
        for _, reverse in ipairs({false, true}) do
            p:ComputeAsync(reverse and b or a, reverse and a or b)
            assert(p.Status == Enum.PathStatus.Success, tostring(p.Status))
            local points = p:GetWaypoints()
            if reverse then
                assert_points(points, {152, 164}, {152, 156})
            else
                assert_points(points, {152, 156}, {152, 164})
            end
        end
    "#,
        180,
    );
}

#[test]
fn coplanar_face_chain_routes_across_three_connected_blocks() {
    scene_for(
        r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local function near(a, b)
            return math.abs(a - b) <= 0.002
        end
        local function assert_points(points, first, last)
            assert(#points == 2, "count " .. #points)
            local a, b = points[1], points[2]
            assert(near(a.Position.X, first[1]) and near(a.Position.Y, 2001) and near(a.Position.Z, first[2]), tostring(a.Position))
            assert(near(b.Position.X, last[1]) and near(b.Position.Y, 2001) and near(b.Position.Z, last[2]), tostring(b.Position))
            for i, wp in ipairs(points) do
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", i .. " action")
            end
        end
        box(160, floorTop - 0.5, 160, 60, 1, 60)
        box(155, floorTop + 20, 154, 12, 40, 8)
        box(155, floorTop + 20, 163, 12, 40, 12)
        box(155, floorTop + 20, 172, 12, 40, 8)
        local p = service:CreatePath({AgentRadius = 2})
        local a, b = Vector3.new(149.5, queryY, 152), Vector3.new(149.5, queryY, 174)
        for _, reverse in ipairs({false, true}) do
            p:ComputeAsync(reverse and b or a, reverse and a or b)
            assert(p.Status == Enum.PathStatus.Success, tostring(p.Status))
            local points = p:GetWaypoints()
            if reverse then
                assert_points(points, {149, 174}, {149, 152})
            else
                assert_points(points, {149, 152}, {149, 174})
            end
        end
    "#,
        180,
    );
}

#[test]
fn covered_coplanar_face_routes_around_the_union() {
    scene_for(
        r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(160, floorTop - 0.5, 160, 60, 1, 60)
        local first = box(155, floorTop + 20, 160, 12, 40, 12)
        local second = box(155, floorTop + 20, 167, 12, 40, 18)
        local cover = box(146, floorTop + 20, 160, 6, 40, 26)
        local p = service:CreatePath({AgentRadius = 2})
        local a, b = Vector3.new(149.5, queryY, 155), Vector3.new(149.5, queryY, 171)
        walkAround(p, a, b, {first, second, cover})
    "#,
        180,
    );
}

#[test]
fn walking_coplanar_faces_require_connected_supported_floor() {
    scene_for(
        r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(160, floorTop - 0.5, 153, 60, 1, 20)
        box(160, floorTop - 0.5, 175, 60, 1, 20)
        box(155, floorTop + 20, 155, 12, 40, 8)
        box(155, floorTop + 20, 173, 12, 40, 8)
        local p = service:CreatePath({AgentRadius = 2, AgentCanJump = false})
        local a, b = Vector3.new(149.5, queryY, 153), Vector3.new(149.5, queryY, 175)
        noPath(p, a, b)
        noPath(p, b, a)
    "#,
        180,
    );
}

#[test]
fn overlapping_blocks_route_around_obstructed_and_rotated_faces() {
    scene_for(
        r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(160, floorTop - 0.5, 160, 60, 1, 60)
        local first = box(155, floorTop + 20, 160, 12, 40, 12)
        local second = box(165, floorTop + 20, 160, 12, 40, 12)
        local approach = box(145, floorTop + 20, 160, 4, 40, 4)
        local p = service:CreatePath({AgentRadius = 2})
        local a, b = Vector3.new(151, queryY, 160), Vector3.new(169, queryY, 160)
        walkAround(p, a, b, {first, second, approach})
        approach:Destroy()
        task.wait(0.25)
        p:ComputeAsync(a, b)
        assert(p.Status == Enum.PathStatus.Success)
        second.CFrame = CFrame.new(165, floorTop + 20, 160) * CFrame.Angles(0, math.pi / 4, 0)
        task.wait(0.25)
        walkAround(p, a, b, {first, second})
        first:Destroy()
        second:Destroy()
    "#,
        240,
    );
}

#[test]
fn rotated_block_empty_corner_reaches_ground_in_both_directions() {
    scene_for(
        r#"
        box(160, 1999.75, 160, 60, 1, 60)
        local wall = box(160, 2020.25, 160, 8, 40, 8)
        wall.CFrame = CFrame.new(wall.Position) * CFrame.Angles(0, math.pi / 4, 0)
        local p = service:CreatePath({AgentRadius = 2})
        local a, b = Vector3.new(155, 2000.5, 155), Vector3.new(170, 2000.5, 155)
        for _, pair in ipairs({{a,b},{b,a}}) do
            p:ComputeAsync(pair[1], pair[2])
            assert(p.Status == Enum.PathStatus.Success)
            local points = p:GetWaypoints()
            assert(points[1].Position == pair[1] + Vector3.new(0, 0.5, 0))
            assert(points[#points].Position == pair[2] + Vector3.new(0, 0.5, 0))
            for _, wp in points do
                local v = wall.CFrame:PointToObjectSpace(wp.Position)
                assert(math.max(math.abs(v.X), math.abs(v.Z)) >= 5.999)
            end
        end
    "#,
        180,
    );
}

#[test]
fn endpoint_marker_faces_match_recorded_studio_waypoints() {
    scene_for(
        r##"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local root = Instance.new("Model")
        root.Name = "__PathEndpointReviewProbe"
        root.Parent = workspace
        local created = {}
        local function own(part)
            table.insert(created, part)
            return part
        end
        local floor = own(Instance.new("Part"))
        floor.Name = "ReviewFloor"
        floor.Anchored = true
        floor.Size = Vector3.new(60, 1, 60)
        floor.CFrame = CFrame.new(160, floorTop - 0.5, 160)
        floor.Parent = root
        task.wait(0.25)
        local function blocker(x, z, width, height)
            local part = own(Instance.new("Part"))
            part.Anchored = true
            part.Size = Vector3.new(width, height, width)
            part.CFrame = CFrame.new(x, floorTop + height / 2, z)
            part.Parent = root
            task.wait(0.25)
            return part
        end
        local function near(a, b)
            return math.abs(a - b) <= 0.002
        end
        local function assert_point(wp, x, y, z, id)
            local p = wp.Position
            assert(near(p.X, x) and near(p.Y, y) and near(p.Z, z),
                id .. " " .. tostring(p) .. " expected " .. x .. "," .. y .. "," .. z)
        end
        local function route(id, x, z, u, v, count)
            local p = service:CreatePath({AgentRadius = 2})
            p:ComputeAsync(Vector3.new(x, queryY, z), Vector3.new(u, queryY, v))
            assert(p.Status == Enum.PathStatus.Success, id .. " status")
            local points = p:GetWaypoints()
            assert(#points == count, id .. " count " .. #points)
            for i, wp in ipairs(points) do
                assert(wp.Position.Y == 2001, id .. " y " .. i)
            end
            p:Destroy()
            return points
        end
        local first = blocker(155, 160, 12, 40)
        local second = blocker(165, 160, 12, 40)
        local points = route("overlap-parts", 151, 160, 169, 160, 12)
        assert_point(points[1], 149, 2001, 160, "overlap start")
        assert_point(points[2], 148.11238, 2001, 163.90027, "overlap turn")
        assert_point(points[3], 147.23224, 2001, 167.76776, "overlap corner")
        assert_point(points[#points], 171, 2001, 160, "overlap finish")
        points = route("overlap-parts-reverse", 169, 160, 151, 160, 12)
        assert_point(points[3], 172.76776, 2001, 152.23224, "overlap reverse corner")
        assert_point(points[4], 168.76776, 2001, 152.23224, "overlap reverse edge")
        points = route("ambiguous", 160, 160, 169, 160, 7)
        assert_point(points[1], 160, 2001, 166, "ambiguous start")
        assert_point(points[5], 172.76776, 2001, 167.76776, "ambiguous corner")
        assert_point(points[#points], 171, 2001, 160, "ambiguous finish")
        points = route("ambiguous-reverse", 169, 160, 160, 160, 7)
        assert_point(points[1], 171, 2001, 160, "ambiguous reverse start")
        assert_point(points[3], 172.76776, 2001, 167.76776, "ambiguous reverse corner")
        assert_point(points[#points], 160, 2001, 166, "ambiguous reverse finish")
        points = route("hidden", 158.5, 160, 169, 160, 7)
        assert_point(points[1], 158.5, 2001, 166, "hidden start")
        assert_point(points[5], 172.76776, 2001, 167.76776, "hidden corner")
        points = route("hidden-reverse", 169, 160, 158.5, 160, 7)
        assert_point(points[3], 172.76776, 2001, 167.76776, "hidden reverse corner")
        assert_point(points[#points], 158.5, 2001, 166, "hidden reverse finish")
        local approach = blocker(145, 160, 4, 40)
        points = route("approach", 151, 160, 169, 160, 12)
        assert_point(points[1], 149, 2001, 160, "approach start")
        assert_point(points[3], 147.23224, 2001, 167.76776, "approach corner")
        points = route("approach-reverse", 169, 160, 151, 160, 12)
        assert_point(points[1], 171, 2001, 160, "approach reverse start")
        assert_point(points[3], 172.76776, 2001, 167.76776, "approach reverse corner")
        assert_point(points[#points], 149, 2001, 160, "approach reverse finish")
        approach:Destroy()
        task.wait(0.3)
        points = route("restored", 151, 160, 169, 160, 12)
        assert_point(points[1], 149, 2001, 160, "restored start")
        points = route("restored-reverse", 169, 160, 151, 160, 12)
        assert_point(points[#points], 149, 2001, 160, "restored reverse finish")
        second.CFrame = CFrame.new(165, floorTop + 20, 160) * CFrame.Angles(0, math.pi / 4, 0)
        task.wait(0.3)
        points = route("rotated", 151, 160, 169, 160, 13)
        assert_point(points[1], 149, 2001, 160, "rotated start")
        assert_point(points[2], 148.01202, 2001, 156.12393, "rotated turn")
        assert_point(points[3], 147.06665, 2001, 152.41502, "rotated corner")
        assert_point(points[12], 173.30969, 2001, 155.04329, "rotated finish corner")
        assert_point(points[#points], 171, 2001, 157, "rotated finish")
        points = route("rotated-reverse", 169, 160, 151, 160, 13)
        assert_point(points[1], 171, 2001, 157, "rotated reverse start")
        assert_point(points[2], 173.30969, 2001, 155.04329, "rotated reverse corner")
        assert_point(points[#points], 149, 2001, 160, "rotated reverse finish")
        second.Size = Vector3.new(12, 40, 18)
        second.CFrame = CFrame.new(155, floorTop + 20, 167)
        task.wait(0.3)
        points = route("shared", 149.5, 155, 149.5, 171, 2)
        assert_point(points[1], 149, 2001, 155, "shared start")
        assert_point(points[2], 149, 2001, 171, "shared finish")
        points = route("shared-reverse", 149.5, 171, 149.5, 155, 2)
        assert_point(points[1], 149, 2001, 171, "shared reverse start")
        assert_point(points[2], 149, 2001, 155, "shared reverse finish")
        second.Size = Vector3.new(12, 40, 12)
        for _, delta in ipairs({-4, 4}) do
            first.CFrame = CFrame.new(155 + delta, floorTop + 20, 160 - delta)
            second.CFrame = CFrame.new(165 + delta, floorTop + 20, 160 - delta)
            task.wait(0.3)
            local top = delta < 0
            points = route("translated" .. delta, 151 + delta, 160 - delta, 169 + delta, 160 - delta, 12)
            assert_point(points[1], 149 + delta, 2001, 160 - delta, "translated start")
            assert_point(points[3], 149 + delta - 1.76776, 2001,
                top and (166 + 1.76776 - delta) or (154 - 1.76776 - delta), "translated corner")
            points = route("translated" .. delta .. "-reverse", 169 + delta, 160 - delta, 151 + delta, 160 - delta, 12)
            assert_point(points[1], 171 + delta, 2001, 160 - delta, "translated reverse start")
            assert_point(points[3], 171 + delta + 1.76776, 2001,
                top and (166 + 1.76776 - delta) or (154 - 1.76776 - delta), "translated reverse corner")
        end
        local function set(p, x, z, w, h, d)
            p.Size = Vector3.new(w, h, d)
            p.CFrame = CFrame.new(x, floorTop + (h == 1 and -0.5 or h / 2), z)
        end
        set(first, 155, 154, 12, 40, 8)
        set(second, 155, 163, 12, 40, 12)
        local third = blocker(155, 172, 12, 40)
        set(third, 155, 172, 12, 40, 8)
        task.wait(0.4)
        points = route("chain", 149.5, 152, 149.5, 174, 2)
        assert_point(points[1], 149, 2001, 152, "chain start")
        assert_point(points[2], 149, 2001, 174, "chain finish")
        points = route("chain-reverse", 149.5, 174, 149.5, 152, 2)
        assert_point(points[1], 149, 2001, 174, "chain reverse start")
        assert_point(points[2], 149, 2001, 152, "chain reverse finish")
        set(first, 155, 160, 12, 40, 12)
        set(second, 155, 167, 12, 40, 18)
        set(third, 146, 160, 6, 40, 26)
        task.wait(0.4)
        points = route("covered", 149.5, 155, 149.5, 171, 18)
        assert_point(points[1], 149.5, 2001, 154, "covered start")
        assert_point(points[5], 162.76776, 2001, 152.23224, "covered first corner")
        assert_point(points[12], 162.76776, 2001, 177.76776, "covered second corner")
        assert_point(points[16], 147.23224, 2001, 177.76776, "covered third corner")
        assert_point(points[#points], 149, 2001, 173, "covered finish")
        points = route("covered-reverse", 149.5, 171, 149.5, 155, 18)
        assert_point(points[1], 149, 2001, 173, "covered reverse start")
        assert_point(points[#points], 149.5, 2001, 154, "covered reverse finish")
        set(first, 155, 155, 12, 40, 8)
        set(second, 155, 173, 12, 40, 8)
        set(floor, 160, 153, 60, 1, 20)
        set(third, 160, 175, 60, 1, 20)
        task.wait(0.4)
        points = route("gap", 149.5, 153, 149.5, 175, 12)
        assert_point(points[1], 149, 2001, 153, "gap start")
        assert_point(points[6], 131.5, 2001, 160, "gap takeoff")
        assert_point(points[7], 131.5, 2001, 166, "gap landing")
        assert_point(points[#points], 149, 2001, 175, "gap finish")
        assert(points[6].Action == Enum.PathWaypointAction.Walk and points[6].Label == "Plastic", "gap takeoff action")
        assert(points[7].Action == Enum.PathWaypointAction.Jump and points[7].Label == "Jump", "gap landing action")
        points = route("gap-reverse", 149.5, 175, 149.5, 153, 12)
        assert_point(points[1], 149, 2001, 175, "gap reverse start")
        assert_point(points[6], 131.5, 2001, 168, "gap reverse takeoff")
        assert_point(points[7], 131.5, 2001, 162, "gap reverse landing")
        assert_point(points[#points], 149, 2001, 153, "gap reverse finish")
        assert(points[7].Action == Enum.PathWaypointAction.Jump and points[7].Label == "Jump", "gap reverse landing action")
        root:Destroy()
    "##,
        900,
    );
}

#[test]
fn a_part_that_already_moved_keeps_its_old_navigation_after_a_nudge() {
    scene_for(
        r#"
        local service = game:GetService("PathfindingService")
        box(-153, 1999.75, 160, 20, 1, 60)
        local far = box(160, 2000.75, 175, 1, 1, 1)
        task.wait(0.25)
        local cases = {
            {7, "NoPath"}, {6.875, "NoPath"}, {7, "NoPath"}, {7.125, "NoPath"}, {7, "NoPath"},
            {6.5, "Success"}, {7, "NoPath"}, {8, "NoPath"}, {7, "NoPath"},
        }
        for i, case in ipairs(cases) do
            far.Size = Vector3.new(20, 1, 60)
            far.CFrame = CFrame.new(-173 - case[1], 1999.75, 160)
            task.wait(0.4)
            local path = service:CreatePath({AgentRadius = 2, AgentCanJump = true})
            path:ComputeAsync(Vector3.new(-153, 2000.5, 160), Vector3.new(-175, 2000.5, 160))
            assert(path.Status.Name == case[2], i .. " " .. path.Status.Name)
            path:Destroy()
        end
    "#,
        360,
    );
}

#[test]
fn a_part_measures_its_drift_from_its_own_last_refresh() {
    scene_for(
        r#"
        local service = game:GetService("PathfindingService")
        local near = box(160, 1999.75, 160, 60, 1, 60)
        local far = box(160, 2000.75, 175, 1, 1, 1)
        task.wait(0.25)
        local statuses = {
            [0] = {"Success", "Success", "NoPath"},
            [0.125] = {"NoPath", "NoPath", "NoPath"},
            [0.5] = {"Success", "Success", "Success"},
            [0.875] = {"Success", "Success", "Success"},
        }
        for _, shift in ipairs({0, 0.125, 0.5, 0.875}) do
            near.Size = Vector3.new(20, 1, 60)
            near.CFrame = CFrame.new(-153 - shift, 1999.75, 160)
            for i, gap in ipairs({6.875, 7, 7.125}) do
                far.Size = Vector3.new(20, 1, 60)
                far.CFrame = CFrame.new(-173 - gap - shift, 1999.75, 160)
                task.wait(0.4)
                local path = service:CreatePath({AgentRadius = 2, AgentCanJump = true})
                path:ComputeAsync(Vector3.new(-153 - shift, 2000.5, 160), Vector3.new(-175 - shift, 2000.5, 160))
                assert(path.Status.Name == statuses[shift][i], shift .. " " .. gap .. " " .. path.Status.Name)
                path:Destroy()
            end
        end
    "#,
        480,
    );
}

#[test]
fn navigation_refresh_uses_first_move_and_measured_translation_threshold() {
    scene_for(
        r#"
        local service = game:GetService("PathfindingService")
        local success, failure = Enum.PathStatus.Success, Enum.PathStatus.NoPath
        local function slabs(z, leftShift, rightShift)
            return {
                left = box(-153 + (leftShift or 0), 1999.75, z, 20, 1, 60),
                right = box(-180 + (rightShift or 0), 1999.75, z, 20, 1, 60),
                z = z,
            }
        end
        local function move(parts, leftShift, rightShift)
            parts.left.CFrame = CFrame.new(-153 + leftShift, 1999.75, parts.z)
            parts.right.CFrame = CFrame.new(-180 + rightShift, 1999.75, parts.z)
        end
        local function query(parts, leftShift, rightShift)
            local a = Vector3.new(-153 + (leftShift or 0), 2001, parts.z)
            local b = Vector3.new(-175 + (rightShift or 0), 2001, parts.z)
            local result = nil
            for _, pair in ipairs({{a, b}, {b, a}}) do
                local path = service:CreatePath({AgentRadius = 2, AgentCanJump = true})
                path:ComputeAsync(pair[1], pair[2])
                local status = path.Status
                path:Destroy()
                if result == nil then
                    result = status
                elseif status ~= result then
                    return "mixed"
                end
            end
            return result
        end
        local function both(parts, z, leftShift, rightShift)
            task.wait()
            assert(query(parts, leftShift, rightShift) == failure)
            move(parts, 0.5, 0.5)
            task.wait()
            assert(query(parts, 0.5, 0.5) == success)
            move(parts, 0, 0)
            task.wait()
            assert(query(parts, 0, 0) == failure)
        end

        local parts = slabs(6912, 0, 0)
        both(parts, 6912, 0, 0)
        move(parts, 0.1875, 0.1875)
        task.wait()
        assert(query(parts, 0.1875, 0.1875) == failure)
        move(parts, 0.2, 0.2)
        task.wait()
        assert(query(parts, 0.2, 0.2) == failure)
        move(parts, 0.20001220703125, 0.20001220703125)
        task.wait()
        assert(query(parts, 0.20001220703125, 0.20001220703125) == success)
        parts.left:Destroy()
        parts.right:Destroy()

        local control = slabs(6976, 0.2, 0.2)
        task.wait()
        assert(query(control, 0.2, 0.2) == success)
        control.left:Destroy()
        control.right:Destroy()

        for _, asymmetric in ipairs({
            {0.1875, 0.2001953125},
            {0.2001953125, 0.1875},
        }) do
            local pair = slabs(7040, 0, 0)
            both(pair, 7040, 0, 0)
            move(pair, asymmetric[1], asymmetric[2])
            task.wait()
            assert(query(pair, asymmetric[1], asymmetric[2]) == success)
            pair.left:Destroy()
            pair.right:Destroy()
        end

        local first = slabs(7104, 0.125, 0.125)
        task.wait()
        assert(query(first, 0.125, 0.125) == success)
        move(first, 0, 0)
        task.wait()
        assert(query(first, 0, 0) == failure)
        first.left:Destroy()
        first.right:Destroy()

        local small = slabs(7168, 0, 0)
        task.wait()
        assert(query(small, 0, 0) == failure)
        move(small, 0.125, 0.125)
        task.wait()
        assert(query(small, 0.125, 0.125) == success)
        move(small, 0, 0)
        task.wait()
        assert(query(small, 0, 0) == success)
        small.left:Destroy()
        small.right:Destroy()

        local hidden = slabs(7232, 0, 0)
        task.wait()
        assert(query(hidden, 0, 0) == failure)
        move(hidden, 0.5, 0.5)
        task.wait()
        move(hidden, 0, 0)
        task.wait()
        move(hidden, 0.03125, 0.03125)
        task.wait()
        assert(query(hidden, 0.03125, 0.03125) == success)
        hidden.left:Destroy()
        hidden.right:Destroy()

        local settle = slabs(7296, 0, 0)
        task.wait()
        assert(query(settle, 0, 0) == failure)
        move(settle, 0.5, 0.5)
        task.wait()
        assert(query(settle, 0.5, 0.5) == success)
        move(settle, 0, 0)
        task.wait()
        assert(query(settle, 0, 0) == failure)
        move(settle, 0.03125, 0.03125)
        task.wait(0.1)
        assert(query(settle, 0.03125, 0.03125) == failure)
        task.wait(0.5)
        assert(query(settle, 0.03125, 0.03125) == failure)
        move(settle, 0.25, 0.25)
        task.wait(0.1)
        assert(query(settle, 0.25, 0.25) == success)
        settle.left:Destroy()
        settle.right:Destroy()
    "#,
        360,
    );
}

#[test]
fn navigation_refresh_rebuilds_when_parts_change_or_are_recreated() {
    scene_for(
        r#"
        local service = game:GetService("PathfindingService")
        local function slabs(z, shift)
            return {
                left = box(-153 + shift, 1999.75, z, 20, 1, 60),
                right = box(-180 + shift, 1999.75, z, 20, 1, 60),
                z = z,
            }
        end
        local function move(parts, shift)
            parts.left.CFrame = CFrame.new(-153 + shift, 1999.75, parts.z)
            parts.right.CFrame = CFrame.new(-180 + shift, 1999.75, parts.z)
        end
        local function query(parts, shift)
            local a, b = Vector3.new(-153 + shift, 2001, parts.z), Vector3.new(-175 + shift, 2001, parts.z)
            local result = nil
            for _, pair in ipairs({{a, b}, {b, a}}) do
                local path = service:CreatePath({AgentRadius = 2, AgentCanJump = true})
                path:ComputeAsync(pair[1], pair[2])
                local status = path.Status
                path:Destroy()
                if result == nil then
                    result = status
                elseif status ~= result then
                    return "mixed"
                end
            end
            return result
        end
        local success, failure = Enum.PathStatus.Success, Enum.PathStatus.NoPath
        local parts = slabs(7424, 0)
        task.wait()
        assert(query(parts, 0) == failure)
        move(parts, 0.5)
        task.wait()
        assert(query(parts, 0.5) == success)
        move(parts, 0)
        task.wait()
        assert(query(parts, 0) == failure)
        move(parts, 0.03125)
        task.wait()
        assert(query(parts, 0.03125) == failure)
        parts.left:Destroy()
        parts.right:Destroy()
        parts = slabs(7424, 0.03125)
        task.wait()
        assert(query(parts, 0.03125) == success)
        move(parts, 0.0625)
        task.wait()
        assert(query(parts, 0.0625) == success)
        parts.left.Size = Vector3.new(20.25, 1, 60)
        task.wait()
        assert(query(parts, 0.0625) == success)
    "#,
        160,
    );
}

#[test]
fn navigation_refresh_isolates_distant_motion_and_structural_changes() {
    scene_for(
        r#"
        local service = game:GetService("PathfindingService")
        local success, failure = Enum.PathStatus.Success, Enum.PathStatus.NoPath
        local function slabs(z, leftShift, rightShift)
            return {
                left = box(-153 + (leftShift or 0), 1999.75, z, 20, 1, 60),
                right = box(-180 + (rightShift or 0), 1999.75, z, 20, 1, 60),
                z = z,
            }
        end
        local function move(parts, leftShift, rightShift)
            parts.left.CFrame = CFrame.new(-153 + leftShift, 1999.75, parts.z)
            parts.right.CFrame = CFrame.new(-180 + rightShift, 1999.75, parts.z)
        end
        local function query(parts, leftShift, rightShift)
            local a = Vector3.new(-153 + (leftShift or 0), 2001, parts.z)
            local b = Vector3.new(-175 + (rightShift or 0), 2001, parts.z)
            local result = nil
            for _, pair in ipairs({{a, b}, {b, a}}) do
                local path = service:CreatePath({AgentRadius = 2, AgentCanJump = true})
                path:ComputeAsync(pair[1], pair[2])
                local status = path.Status
                path:Destroy()
                if result == nil then
                    result = status
                elseif status ~= result then
                    return "mixed"
                end
            end
            return result
        end
        local function history(parts)
            task.wait()
            assert(query(parts, 0, 0) == failure)
            move(parts, 0.5, 0.5)
            task.wait()
            assert(query(parts, 0.5, 0.5) == success)
            move(parts, 0, 0)
            task.wait()
            assert(query(parts, 0, 0) == failure)
        end

        local parts = slabs(6912, 0, 0)
        local far = box(5000, 2000, 12000, 4, 4, 4)
        history(parts)
        move(parts, 0.2, 0.2)
        far.CFrame = CFrame.new(5000.5, 2000, 12000)
        task.wait()
        assert(query(parts, 0.2, 0.2) == failure)
        parts.left:Destroy()
        parts.right:Destroy()
        far:Destroy()

        local second = slabs(6912, 0, 0)
        history(second)
        move(second, 0.2, 0.2)
        local distant = box(5000, 2000, 12000, 4, 4, 4)
        task.wait()
        assert(query(second, 0.2, 0.2) == failure)
        distant:Destroy()
        task.wait()
        assert(query(second, 0.2, 0.2) == failure)
        move(second, 0, 0)
        task.wait()
        assert(query(second, 0, 0) == failure)
        move(second, 0.5, 0.5)
        task.wait()
        assert(query(second, 0.5, 0.5) == success)
        second.left:Destroy()
        second.right:Destroy()

        local third = slabs(6912, 0, 0)
        local far3 = box(5000, 2000, 12000, 4, 4, 4)
        task.wait()
        assert(query(third, 0, 0) == failure)
        far3.CFrame = CFrame.new(5000, 2000, 12000.03125)
        task.wait()
        assert(query(third, 0, 0) == failure)
        move(third, 0.2, 0.2)
        task.wait()
        assert(query(third, 0.2, 0.2) == success)
        third.left:Destroy()
        third.right:Destroy()
        far3:Destroy()
    "#,
        320,
    );
}

#[test]
fn navigation_refresh_isolates_distant_unanchored_part_motion() {
    scene_for(
        r#"
        local service = game:GetService("PathfindingService")
        local success, failure = Enum.PathStatus.Success, Enum.PathStatus.NoPath
        local function slabs(z, leftShift, rightShift)
            return {
                left = box(-153 + (leftShift or 0), 1999.75, z, 20, 1, 60),
                right = box(-180 + (rightShift or 0), 1999.75, z, 20, 1, 60),
                z = z,
            }
        end
        local function move(parts, leftShift, rightShift)
            parts.left.CFrame = CFrame.new(-153 + leftShift, 1999.75, parts.z)
            parts.right.CFrame = CFrame.new(-180 + rightShift, 1999.75, parts.z)
        end
        local function query(parts, leftShift, rightShift)
            local a = Vector3.new(-153 + (leftShift or 0), 2001, parts.z)
            local b = Vector3.new(-175 + (rightShift or 0), 2001, parts.z)
            local result = nil
            for _, pair in ipairs({{a, b}, {b, a}}) do
                local path = service:CreatePath({AgentRadius = 2, AgentCanJump = true})
                path:ComputeAsync(pair[1], pair[2])
                local status = path.Status
                path:Destroy()
                if result == nil then
                    result = status
                elseif status ~= result then
                    return "mixed"
                end
            end
            return result
        end
        local parts = slabs(6912, 0, 0)
        task.wait()
        assert(query(parts, 0, 0) == failure)
        move(parts, 0.5, 0.5)
        task.wait()
        assert(query(parts, 0.5, 0.5) == success)
        move(parts, 0, 0)
        task.wait()
        assert(query(parts, 0, 0) == failure)
        move(parts, 0.2, 0.2)
        local loose = Instance.new("Part")
        loose.Anchored = false
        loose.CanCollide = true
        loose.Size = Vector3.new(4, 4, 4)
        loose.Position = Vector3.new(0, 80, 0)
        loose.Parent = workspace
        task.wait(0.2)
        loose.Position = Vector3.new(0, 60, 0)
        task.wait()
        assert(query(parts, 0.2, 0.2) == failure)
        loose:Destroy()
        task.wait()
        assert(query(parts, 0.2, 0.2) == failure)
        parts.left:Destroy()
        parts.right:Destroy()
    "#,
        220,
    );
}

#[test]
fn boundary_portal_controls_follow_floor_extent_and_height() {
    scene_for(
        r#"
        local wide_floor = box(0, 99.5, 0, 80, 1, 80)
        local a, b = Vector3.new(-15, 100, 0), Vector3.new(15, 100, 0)
        local wide = service:CreatePath({AgentRadius = 1, AgentCanJump = false, WaypointSpacing = math.huge})
        local points = route(wide, a, b, math.huge)
        assert(#points == 3)
        local mid = points[2].Position
        assert(mid.X == 0 and mid.Y == 100 and mid.Z == 1.5, tostring(mid))
        wide_floor:Destroy()
        box(0, 100, 0, 80, 1, 80)
        local fractional = service:CreatePath({AgentRadius = 1, AgentCanJump = false, WaypointSpacing = math.huge})
        local f = Vector3.new(-15, 100.5, 0)
        local g = Vector3.new(15, 100.5, 0)
        assert(#route(fractional, f, g, math.huge) == 2)
        local narrow = service:CreatePath({AgentRadius = 1, AgentCanJump = false, WaypointSpacing = 4})
        local near = Vector3.new(-15, 2200, 0)
        local far = Vector3.new(15, 2200, 0)
        box(0, 2199.5, 0, 50, 1, 16)
        assert(#route(narrow, near, far) == 9)
    "#,
        160,
    );
}

#[test]
fn a_taller_agent_narrows_a_low_lintel_for_later_agents() {
    scene(
        r#"
        local far = box(0, 40, 20, 80, 1, 80)
        local first = service:CreatePath({AgentRadius = 1, WaypointSpacing = 4})
        first:ComputeAsync(Vector3.new(-15, 41, 20), Vector3.new(15, 41, 20))
        assert(first.Status == Enum.PathStatus.Success)
        far:Destroy()
        box(0, 99.5, 0, 60, 1, 60)
        box(0, 103, -16, 2, 6, 29)
        box(0, 103, 16, 2, 6, 29)
        box(0, 106, 0, 2, 4, 6)
        for _, height in {2, 3, 4, 4.5, 5, 6} do
            local p = service:CreatePath({AgentRadius = 1, AgentHeight = height, AgentCanJump = false})
            noPath(p, Vector3.new(-12, 100, 0), Vector3.new(12, 100, 0))
        end
    "#,
    );
}

#[test]
fn a_short_agent_does_not_pass_through_a_wall() {
    scene(
        r#"
        box(0, 99.5, 0, 40, 1, 20)
        box(0, 104, 0, 2, 8, 30)
        local p = service:CreatePath({AgentRadius = 1, AgentHeight = 0.5, AgentCanJump = false})
        noPath(p, Vector3.new(-12, 100, 0), Vector3.new(12, 100, 0))
    "#,
    );
}

#[test]
fn a_new_wall_stays_unreported_until_it_settles_or_a_route_recomputes() {
    scene_for(
        r#"
        box(0, 39.5, 0, 80, 1, 80)
        local a, b = Vector3.new(-15, 40, 0), Vector3.new(15, 40, 0)
        local p = service:CreatePath({AgentRadius = 2, AgentCanJump = false})
        p:ComputeAsync(a, b)
        assert(p.Status == Enum.PathStatus.Success)
        local events = listen(p)
        local wall = box(-15, 44, 0, 2, 8, 2)
        task.wait(0.1)
        assert(p:CheckOcclusionAsync(1) == -1 and #events == 0)
        service:CreatePath():ComputeAsync(a, b)
        task.wait(0.2)
        assert(p:CheckOcclusionAsync(1) == 1 and #events == 0)
        wall.Position += Vector3.new(0, 12, 0)
        task.wait(0.2)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "U1,U2", table.concat(events, ","))
    "#,
        120,
    );
}

const JUMPS: &str = r#"
    local function at(options, a, b)
        local p = service:CreatePath(options)
        p:ComputeAsync(a, b)
        if p.Status ~= Enum.PathStatus.Success then
            return p.Status.Name
        end
        local found = {}
        for _, wp in p:GetWaypoints() do
            table.insert(found, string.format("%.4f,%.4f", wp.Position.X, wp.Position.Z))
        end
        return table.concat(found, " ")
    end
    local function expect(label, found, wanted)
        assert(found == wanted, label .. " " .. found)
    end
    local function agent(radius, height)
        return {AgentRadius = radius, AgentHeight = height, AgentCanJump = true, WaypointSpacing = math.huge}
    end
"#;

fn jumps(script: &str) {
    scene(&format!("{JUMPS}{script}"));
}

#[test]
fn a_jumping_agent_uses_the_doorway_until_a_taller_agent_closes_it() {
    jumps(
        r#"
        box(256, 99.5, 0, 60, 1, 60)
        box(256, 103, -16, 2, 6, 29)
        box(256, 103, 16, 2, 6, 29)
        box(256, 106, 0, 2, 4, 6)
        local a, b = Vector3.new(244, 100, 0), Vector3.new(268, 100, 0)
        for _, height in {2, 4} do
            expect("height " .. height, at(agent(1, height), a, b),
                "244.0000,0.0000 256.0000,0.5000 268.0000,0.0000")
        end
        for _, height in {4.5, 5} do
            expect("height " .. height, at(agent(1, height), a, b),
                "244.0000,0.0000 253.0000,-7.5000 258.0000,-7.5000 268.0000,0.0000")
        end
    "#,
    );
}

#[test]
fn a_thin_wall_is_jumped_only_when_that_beats_walking_around_it() {
    jumps(
        r#"
        box(30, 99.5, 20, 40, 1, 20)
        box(30, 102, 16, 2, 4, 12)
        local a, b = Vector3.new(20, 100, 14), Vector3.new(40, 100, 14)
        expect("narrow", at(agent(1), a, b), "20.0000,14.0000 27.0000,14.5000 32.0000,14.5000 40.0000,14.0000")
        expect("wide", at(agent(2), a, b), "20.0000,14.0000 26.0000,14.5000 32.0000,14.5000 40.0000,14.0000")
        a, b = Vector3.new(20, 100, 20), Vector3.new(40, 100, 18)
        expect("narrow end", at(agent(1), a, b), "20.0000,20.0000 28.8363,23.4910 31.3114,23.4673 40.0000,18.0000")
        expect("wide end", at(agent(2), a, b), "20.0000,20.0000 28.7272,24.4851 31.5190,24.4455 40.0000,18.0000")
    "#,
    );
}

#[test]
fn a_wall_jump_marks_its_landing() {
    jumps(
        r#"
        box(30, 99.5, 20, 40, 1, 20)
        box(30, 102, 20, 2, 4, 20)
        local p = service:CreatePath(agent(1))
        p:ComputeAsync(Vector3.new(20, 100, 20), Vector3.new(40, 100, 20))
        local actions = {}
        for _, wp in p:GetWaypoints() do
            table.insert(actions, wp.Action.Name)
        end
        expect("actions", table.concat(actions, " "), "Walk Walk Jump Walk")
    "#,
    );
}

#[test]
fn a_block_beside_the_line_or_too_tall_is_not_jumped() {
    jumps(
        r#"
        box(30, 99.5, 20, 40, 1, 20)
        for _, height in {2, 4, 7} do
            local pillar = box(30, 100 + height / 2, 19, 4, height, 6)
            expect("height " .. height, at(agent(1), Vector3.new(20, 100, 22), Vector3.new(40, 100, 24)),
                "20.0000,22.0000 40.0000,24.0000")
            pillar:Destroy()
        end
        local top = box(30, 106.5, 20, 2, 13, 20)
        expect("tall", at(agent(1), Vector3.new(20, 100, 14), Vector3.new(40, 100, 14)), "NoPath")
    "#,
    );
}

#[test]
fn a_gap_takeoff_keeps_the_radius_from_a_whole_number_edge() {
    jumps(
        r#"
        box(20, 99.5, 20, 20, 1, 20)
        for _, gap in {1, 3, 6} do
            local far = box(40 + gap, 99.5, 20, 20, 1, 20)
            for radius = 1, 2 do
                expect("gap " .. gap, at(agent(radius), Vector3.new(20, 100, 20), Vector3.new(42 + gap, 100, 20)),
                    string.format("20.0000,20.0000 %d.0000,19.5000 %d.0000,19.5000 %d.0000,20.0000",
                        29 - radius, 31 + gap, 42 + gap))
            end
            far:Destroy()
        end
    "#,
    );
}

#[test]
fn a_wall_between_whole_positions_is_still_jumped() {
    jumps(
        r#"
        box(32, 99.5, 32, 40, 1, 30)
        for _, case in {{2, 0.25, 1}, {2, 0.5, 1}, {2, 0.75, 1}, {3, 0, 1.5}} do
            local thick, shift, radius = case[1], case[2], case[3]
            local wall = box(32 + shift, 102, 32, thick, 4, 30)
            local found = at(agent(radius), Vector3.new(18, 100, 32), Vector3.new(46, 100, 32))
            local lo = math.floor(32 + shift - thick / 2)
            local hi = math.ceil(32 + shift + thick / 2)
            expect("shift " .. shift, found, string.format("18.0000,32.0000 %.4f,31.5000 %.4f,31.5000 46.0000,32.0000",
                lo - radius - 1, hi + 1))
            wall:Destroy()
        end
    "#,
    );
}

#[test]
fn a_short_low_wall_between_tall_ones_is_jumped() {
    jumps(
        r#"
        local wanted = {
            ["depth6-r1-z-4"] = "532.0000,28.0000 541.0000,29.5000 546.0000,29.5000 556.0000,28.0000",
            ["depth6-r1-z0"] = "532.0000,32.0000 541.0000,31.5000 546.0000,31.5000 556.0000,32.0000",
            ["depth6-r1-z3"] = "532.0000,35.0000 541.0000,34.5000 546.0000,34.5000 556.0000,35.0000",
            ["depth6-r2-z-4"] = "532.0000,28.0000 540.0000,29.5000 546.0000,29.5000 556.0000,28.0000",
            ["depth6-r2-z0"] = "532.0000,32.0000 540.0000,31.5000 546.0000,31.5000 556.0000,32.0000",
            ["depth6-r2-z3"] = "532.0000,35.0000 540.0000,34.5000 546.0000,34.5000 556.0000,35.0000",
            ["depth8-r1-z-4"] = "532.0000,28.0000 541.0000,28.5000 546.0000,28.5000 556.0000,28.0000",
            ["depth8-r1-z0"] = "532.0000,32.0000 541.0000,31.5000 546.0000,31.5000 556.0000,32.0000",
            ["depth8-r1-z3"] = "532.0000,35.0000 541.0000,34.5000 546.0000,34.5000 556.0000,35.0000",
            ["depth8-r2-z-4"] = "532.0000,28.0000 540.0000,28.5000 546.0000,28.5000 556.0000,28.0000",
            ["depth8-r2-z0"] = "532.0000,32.0000 540.0000,31.5000 546.0000,31.5000 556.0000,32.0000",
            ["depth8-r2-z3"] = "532.0000,35.0000 540.0000,34.5000 546.0000,34.5000 556.0000,35.0000",
            ["depth9-r1-z-4"] = "532.0000,28.0000 541.0000,28.5000 546.0000,28.5000 556.0000,28.0000",
            ["depth9-r1-z0"] = "532.0000,32.0000 541.0000,31.5000 546.0000,31.5000 556.0000,32.0000",
            ["depth9-r1-z3"] = "532.0000,35.0000 541.0000,34.5000 546.0000,34.5000 556.0000,35.0000",
            ["depth9-r2-z-4"] = "532.0000,28.0000 540.0000,28.5000 546.0000,28.5000 556.0000,28.0000",
            ["depth9-r2-z0"] = "532.0000,32.0000 540.0000,31.5000 546.0000,31.5000 556.0000,32.0000",
            ["depth9-r2-z3"] = "532.0000,35.0000 540.0000,34.5000 546.0000,34.5000 556.0000,35.0000",
            ["depth10-r1-z-4"] = "532.0000,28.0000 541.0000,27.5000 546.0000,27.5000 556.0000,28.0000",
            ["depth10-r1-z0"] = "532.0000,32.0000 541.0000,31.5000 546.0000,31.5000 556.0000,32.0000",
            ["depth10-r1-z3"] = "532.0000,35.0000 541.0000,34.5000 546.0000,34.5000 556.0000,35.0000",
            ["depth10-r2-z-4"] = "532.0000,28.0000 540.0000,27.5000 546.0000,27.5000 556.0000,28.0000",
            ["depth10-r2-z0"] = "532.0000,32.0000 540.0000,31.5000 546.0000,31.5000 556.0000,32.0000",
            ["depth10-r2-z3"] = "532.0000,35.0000 540.0000,34.5000 546.0000,34.5000 556.0000,35.0000",
        }
        for _, depth in {6, 8, 9, 10} do
            local side = (30 - depth) / 2
            local made = {
                box(544, 99.5, 32, 40, 1, 30),
                box(544, 102, 32, 2, 4, depth),
                box(544, 106, 32 + (depth + 30) / 4, 2, 12, side),
                box(544, 106, 32 - (depth + 30) / 4, 2, 12, side),
            }
            for radius = 1, 2 do
                for _, z in {-4, 0, 3} do
                    local name = "depth" .. depth .. "-r" .. radius .. "-z" .. z
                    expect(name, at(agent(radius), Vector3.new(532, 100, 32 + z), Vector3.new(556, 100, 32 + z)), wanted[name])
                end
            end
            for _, part in made do
                part:Destroy()
            end
        end
    "#,
    );
}

#[test]
fn a_wall_with_one_free_end_is_jumped_at_any_height() {
    jumps(
        r#"
        box(800, 99.5, 32, 40, 1, 40)
        local wanted = {
            ["rise4-z-10"] = "790.0000,22.0000 797.0000,22.5000 802.0000,22.5000 810.0000,22.0000",
            ["rise4-z-4"] = "790.0000,28.0000 797.0000,28.5000 802.0000,28.5000 810.0000,28.0000",
            ["rise4-z0"] = "790.0000,32.0000 797.0000,32.5000 802.0000,32.5000 810.0000,32.0000",
            ["rise4-z3"] = "790.0000,35.0000 797.0000,35.5000 802.0000,35.5000 810.0000,35.0000",
        }
        for _, height in {2, 3, 4, 6} do
            local wall = box(800, 100 + height / 2, 26, 2, height, 28)
            for _, z in {-10, -4, 0, 3} do
                expect("rise " .. height .. " z " .. z,
                    at(agent(1), Vector3.new(790, 100, 32 + z), Vector3.new(810, 100, 32 + z)), wanted["rise4-z" .. z])
            end
            wall:Destroy()
        end
    "#,
    );
}

#[test]
fn a_thick_wall_is_climbed_and_left_by_two_jumps() {
    jumps(
        r#"
        box(1056, 99.5, 32, 40, 1, 30)
        local wanted = {
            ["thick4-r1"] = "1042.0000,34.0000 1052.0000,31.5000 1059.0000,31.5000 1070.0000,29.0000",
            ["thick4-r1-back"] = "1070.0000,29.0000 1060.0000,31.5000 1053.0000,31.5000 1042.0000,34.0000",
            ["thick4-r1.5"] = "1042.0000,34.0000 1051.5000,31.5000 1059.0000,31.5000 1070.0000,29.0000",
            ["thick4-r1.5-back"] = "1070.0000,29.0000 1060.5000,31.5000 1053.0000,31.5000 1042.0000,34.0000",
            ["thick4-r3"] = "1042.0000,34.0000 1050.0000,31.5000 1059.0000,31.5000 1070.0000,29.0000",
            ["thick4-r3-back"] = "1070.0000,29.0000 1062.0000,31.5000 1053.0000,31.5000 1042.0000,34.0000",
            ["thick6-r1"] = "1042.0000,34.0000 1051.0000,32.5000 1054.0000,32.5000 1058.0000,31.5000 1061.0000,31.5000 1070.0000,29.0000",
            ["thick6-r1-back"] = "1070.0000,29.0000 1061.0000,30.5000 1058.0000,30.5000 1054.0000,31.5000 1051.0000,31.5000 1042.0000,34.0000",
            ["thick6-r1.5"] = "1042.0000,34.0000 1050.5000,32.5000 1054.0000,32.5000 1058.0000,31.5000 1061.5000,31.5000 1070.0000,29.0000",
            ["thick6-r1.5-back"] = "1070.0000,29.0000 1061.5000,30.5000 1058.0000,30.5000 1054.0000,31.5000 1050.5000,31.5000 1042.0000,34.0000",
            ["thick6-r3"] = "1042.0000,34.0000 1049.0000,32.5000 1054.0000,32.5000 1058.0000,31.5000 1063.0000,31.5000 1070.0000,29.0000",
            ["thick6-r3-back"] = "1070.0000,29.0000 1063.0000,30.5000 1058.0000,30.5000 1054.0000,31.5000 1049.0000,31.5000 1042.0000,34.0000",
        }
        for _, thick in {4, 6} do
            local wall = box(1056, 102, 32, thick, 4, 30)
            local a, b = Vector3.new(1042, 100, 34), Vector3.new(1070, 100, 29)
            for _, radius in {1, 1.5, 3} do
                local name = "thick" .. thick .. "-r" .. radius
                expect(name, at(agent(radius), a, b), wanted[name])
                expect(name, at(agent(radius), b, a), wanted[name .. "-back"])
            end
            wall:Destroy()
        end
        box(1056, 102, 32, 6, 4, 30)
        local p = service:CreatePath(agent(1))
        p:ComputeAsync(Vector3.new(1042, 100, 34), Vector3.new(1070, 100, 29))
        local found = {}
        for _, wp in p:GetWaypoints() do
            table.insert(found, wp.Action.Name .. wp.Position.Y)
        end
        expect("actions", table.concat(found, " "), "Walk100 Walk100 Jump104 Walk104 Jump100 Walk100")
    "#,
    );
}

#[test]
fn a_wall_across_z_is_jumped_on_the_upper_lane() {
    jumps(
        r#"
        box(32, 99.5, 1312, 30, 1, 40)
        box(32, 102, 1312, 30, 4, 2)
        local wanted = {
            ["z-x-5-r1"] = "27.0000,1298.0000 27.5000,1309.0000 27.5000,1314.0000 27.0000,1326.0000",
            ["z-x-5-r1-back"] = "27.0000,1326.0000 27.5000,1315.0000 27.5000,1310.0000 27.0000,1298.0000",
            ["z-x-5-r2"] = "27.0000,1298.0000 27.5000,1308.0000 27.5000,1314.0000 27.0000,1326.0000",
            ["z-x-5-r2-back"] = "27.0000,1326.0000 27.5000,1316.0000 27.5000,1310.0000 27.0000,1298.0000",
            ["z-x0-r1"] = "32.0000,1298.0000 32.5000,1309.0000 32.5000,1314.0000 32.0000,1326.0000",
            ["z-x0-r1-back"] = "32.0000,1326.0000 32.5000,1315.0000 32.5000,1310.0000 32.0000,1298.0000",
            ["z-x0-r2"] = "32.0000,1298.0000 32.5000,1308.0000 32.5000,1314.0000 32.0000,1326.0000",
            ["z-x0-r2-back"] = "32.0000,1326.0000 32.5000,1316.0000 32.5000,1310.0000 32.0000,1298.0000",
            ["z-x6-r1"] = "38.0000,1298.0000 38.5000,1309.0000 38.5000,1314.0000 38.0000,1326.0000",
            ["z-x6-r1-back"] = "38.0000,1326.0000 38.5000,1315.0000 38.5000,1310.0000 38.0000,1298.0000",
            ["z-x6-r2"] = "38.0000,1298.0000 38.5000,1308.0000 38.5000,1314.0000 38.0000,1326.0000",
            ["z-x6-r2-back"] = "38.0000,1326.0000 38.5000,1316.0000 38.5000,1310.0000 38.0000,1298.0000",
            ["spaced"] = "32.0000,1298.0000 32.5405,1301.9634 33.0809,1305.9268 33.5000,1309.0000 33.5000,1314.0000 33.9961,1317.9691 34.4923,1321.9382 34.9884,1325.9073 35.0000,1326.0000",
            ["spaced-back"] = "35.0000,1326.0000 34.4595,1322.0366 33.9191,1318.0732 33.5000,1315.0000 33.5000,1310.0000 33.0039,1306.0309 32.5077,1302.0618 32.0116,1298.0927 32.0000,1298.0000",
        }
        for _, x in {-5, 0, 6} do
            local a, b = Vector3.new(32 + x, 100, 1298), Vector3.new(32 + x, 100, 1326)
            for radius = 1, 2 do
                local name = "z-x" .. x .. "-r" .. radius
                expect(name, at(agent(radius), a, b), wanted[name])
                expect(name, at(agent(radius), b, a), wanted[name .. "-back"])
            end
        end
        local options = agent(1)
        options.WaypointSpacing = 4
        local a, b = Vector3.new(32, 100, 1298), Vector3.new(35, 100, 1326)
        expect("spaced", at(options, a, b), wanted["spaced"])
        expect("spaced back", at(options, b, a), wanted["spaced-back"])
    "#,
    );
}

#[test]
fn a_closed_doorway_is_passed_over_the_middle_of_its_wall() {
    jumps(
        r#"
        local wanted = {
            ["door1-w1.5-h5"] = "244.0000,0.0000 253.0000,-7.5000 258.0000,-7.5000 268.0000,0.0000",
            ["door1-w1.5-h5-back"] = "268.0000,0.0000 259.0000,-7.5000 254.0000,-7.5000 244.0000,0.0000",
            ["door1-w3-h5"] = "244.0000,0.0000 253.0000,-8.5000 258.0000,-8.5000 268.0000,0.0000",
            ["door1-w3-h5-back"] = "268.0000,0.0000 259.0000,-8.5000 254.0000,-8.5000 244.0000,0.0000",
            ["door2-w1.5-h5"] = "276.0000,32.0000 285.0000,24.5000 290.0000,24.5000 300.0000,32.0000",
            ["door2-w1.5-h5-back"] = "300.0000,32.0000 291.0000,39.5000 286.0000,39.5000 276.0000,32.0000",
            ["door2-w3-h5"] = "276.0000,32.0000 285.0000,23.5000 290.0000,23.5000 300.0000,32.0000",
            ["door2-w3-h5-back"] = "300.0000,32.0000 291.0000,40.5000 286.0000,40.5000 276.0000,32.0000",
            ["door3-w1.5-h5-back"] = "287.0000,11.0000 278.0000,8.5000 273.0000,8.5000 263.0000,11.0000",
            ["door3-w3-h5-back"] = "287.0000,11.0000 278.0000,7.5000 273.0000,7.5000 263.0000,11.0000",
        }
        for i, place in {{256, 0}, {288, 32}, {275, 11}} do
            local x, z = place[1], place[2]
            box(x, 99.5, z, 60, 1, 60)
            for _, wide in {1.5, 3} do
                box(x, 103, z - (30 + wide) / 2, 2, 6, 30 - wide)
                box(x, 103, z + (30 + wide) / 2, 2, 6, 30 - wide)
                box(x, 106, z, 2, 4, wide * 2)
                local name = "door" .. i .. "-w" .. wide .. "-h5"
                local a, b = Vector3.new(x - 12, 100, z), Vector3.new(x + 12, 100, z)
                if wanted[name] then
                    expect(name, at(agent(1, 5), a, b), wanted[name])
                end
                expect(name .. " back", at(agent(1, 5), b, a), wanted[name .. "-back"])
                for _, part in workspace:GetChildren() do
                    if part:IsA("Part") and part.Position.Y > 100 then
                        part:Destroy()
                    end
                end
            end
            for _, part in workspace:GetChildren() do
                if part:IsA("Part") then
                    part:Destroy()
                end
            end
        end
    "#,
    );
}

#[test]
fn a_raised_slab_is_climbed_unless_its_top_is_covered() {
    jumps(
        r#"
        box(160, 99.5, 160, 60, 1, 60)
        box(160, 103.5, 160, 14, 1, 14)
        local a, b = Vector3.new(170, 100, 160), Vector3.new(150, 100, 160)
        expect("raised", at(agent(2), a, b),
            "170.0000,160.0000 170.0000,159.5000 166.0000,159.5000 154.0000,159.5000 150.0000,159.5000 150.0000,160.0000")
        box(160, 106, 160, 14, 1, 14)
        local p = service:CreatePath(agent(2))
        p:ComputeAsync(a, b)
        for _, wp in p:GetWaypoints() do
            assert(wp.Action == Enum.PathWaypointAction.Walk)
        end
    "#,
    );
}

#[test]
fn a_start_inside_the_takeoff_steps_back_before_jumping() {
    jumps(
        r#"
        box(3104, 99.5, 32, 40, 1, 30)
        box(3104, 102, 32, 2, 4, 30)
        local goal = Vector3.new(3116, 100, 32)
        for _, case in {{-1.5, 1, -3}, {-2, 1, -3}, {-2.5, 1, -3}, {-3, 2, -4}} do
            local x, radius, takeoff = case[1], case[2], case[3]
            local a = Vector3.new(3104 + x, 100, 32)
            expect("from " .. x, at(agent(radius), a, goal), string.format(
                "%.4f,32.0000 %.4f,31.5000 3106.0000,31.5000 3116.0000,32.0000", 3104 + x, 3104 + takeoff))
            expect("to " .. x, at(agent(radius), goal, a), string.format(
                "3116.0000,32.0000 %.4f,31.5000 3102.0000,31.5000 %.4f,32.0000", 3104 - takeoff, 3104 + x))
        end
        local close = Vector3.new(3102.5, 100, 32)
        local walker = agent(1)
        walker.AgentCanJump = false
        expect("walking only", at(walker, close, goal), "NoPath")
        local blocker = box(3102.5, 106, 32, 0.5, 12, 30)
        expect("unrelated obstacle", at(agent(1), close, goal), "NoPath")
        blocker:Destroy()
        local a = Vector3.new(3101.5, 100, 32)
        local behind = box(3100.5, 106, 32, 2, 12, 30)
        expect("half the room to step back", at(agent(1), a, goal),
            "3102.0000,32.0000 3102.2500,31.5000 3106.0000,31.5000 3116.0000,32.0000")
        behind:Destroy()
        expect("room again", at(agent(1), a, goal),
            "3101.5000,32.0000 3101.0000,31.5000 3106.0000,31.5000 3116.0000,32.0000")
    "#,
    );
}

#[test]
fn a_start_on_a_narrow_ledge_steps_back_half_way_to_jump() {
    jumps(
        r#"
        box(3113.25, 99.5, 32, 22.5, 1, 30)
        box(3104, 102, 32, 2, 4, 30)
        expect("ledge", at(agent(1), Vector3.new(3102.5, 100, 32), Vector3.new(3116, 100, 32)),
            "3102.5000,32.0000 3102.2500,31.5000 3106.0000,31.5000 3116.0000,32.0000")
    "#,
    );
}

const TWO_WALLS: &str = r#"
    box(3360, 99.5, 32, 60, 1, 30)
    local a, b = Vector3.new(3342, 100, 32), Vector3.new(3378, 100, 32)
"#;

#[test]
fn two_walls_in_a_row_are_jumped_one_after_the_other() {
    jumps(&format!(
        "{TWO_WALLS}{}",
        r#"
        box(3355, 102, 32, 2, 4, 30)
        box(3365, 102, 32, 2, 4, 30)
        expect("forward", at(agent(1), a, b),
            "3342.0000,32.0000 3352.0000,31.5000 3357.0000,31.5000 3362.0000,31.5000 3367.0000,31.5000 3378.0000,32.0000")
        expect("back", at(agent(1), b, a),
            "3378.0000,32.0000 3368.0000,31.5000 3363.0000,31.5000 3358.0000,31.5000 3353.0000,31.5000 3342.0000,32.0000")
        local p = service:CreatePath(agent(1))
        p:ComputeAsync(a, b)
        local actions = {}
        for _, wp in p:GetWaypoints() do
            table.insert(actions, wp.Action.Name)
        end
        expect("actions", table.concat(actions, " "), "Walk Walk Jump Walk Jump Walk")
        local still = agent(1)
        still.AgentCanJump = false
        expect("walking", at(still, a, b), "NoPath")
    "#
    ));
}

#[test]
fn two_walls_are_refused_when_either_or_the_space_between_is_filled() {
    jumps(&format!(
        "{TWO_WALLS}{}",
        r#"
        local first = box(3355, 102, 32, 2, 4, 30)
        local second = box(3365, 106, 32, 2, 12, 30)
        expect("tall second", at(agent(1), a, b), "NoPath")
        expect("tall first", at(agent(1), b, a), "NoPath")
        second:Destroy()
        second = box(3365, 102, 32, 2, 4, 30)
        local between = box(3360, 106, 32, 2, 12, 30)
        expect("closed between", at(agent(1), a, b), "NoPath")
        expect("closed between back", at(agent(1), b, a), "NoPath")
        between:Destroy()
        second:Destroy()
        second = box(3359, 102, 32, 2, 4, 30)
        expect("short floor between", at(agent(2), a, b),
            "3342.0000,32.0000 3351.0000,31.5000 3357.0000,31.5000 3356.7500,31.5000 3361.0000,31.5000 3378.0000,32.0000")
        expect("short floor between back", at(agent(2), b, a),
            "3378.0000,32.0000 3363.0000,31.5000 3357.0000,31.5000 3357.2500,31.5000 3353.0000,31.5000 3342.0000,32.0000")
    "#
    ));
}

#[test]
fn staggered_low_walls_are_crossed_with_clearance_between_them() {
    jumps(&format!(
        "{TWO_WALLS}{}",
        r#"
        for _, case in {{3350, 1}, {3370, -1}} do
            local x, side = case[1], case[2]
            box(x, 102, 32 + side * 10, 2, 4, 10)
            box(x, 106, 32 - side * 5, 2, 12, 20)
        end
        for _, ends in {{a, b}, {b, a}} do
            local p = service:CreatePath(agent(1))
            p:ComputeAsync(ends[1], ends[2])
            assert(p.Status == Enum.PathStatus.Success, p.Status.Name)
            local points, jumped = p:GetWaypoints(), 0
            for i, wp in points do
                if wp.Action == Enum.PathWaypointAction.Jump then
                    jumped += 1
                    local from, to = points[i - 1].Position, wp.Position
                    local x = (from.X + to.X) / 2 < 3360 and 3350 or 3370
                    assert((from.X - x) * (to.X - x) < 0, "jump " .. i)
                    assert(from.Z == to.Z and (x == 3350) == (from.Z > 32), "lane " .. from.Z)
                    assert(math.abs(from.X - x) >= 2, "takeoff " .. from.X)
                end
            end
            assert(jumped == 2, "jumps " .. jumped)
        end
    "#
    ));
}

#[test]
fn moving_avatar_does_not_block_its_own_jump_route() {
    jumps(
        r#"
        box(3104, 99.5, 32, 40, 1, 30)
        box(3104, 102, 32, 2, 4, 30)
        local a = Vector3.new(3092, 100, 32)
        local b = Vector3.new(3116, 100, 32)
        local model = Instance.new("Model", workspace)
        Instance.new("Humanoid", model)
        local body = box(3092, 103, 32, 2, 2, 1)
        body.Name = "HumanoidRootPart"
        body.Parent = model
        body.Anchored = false
        expect("avatar", at(agent(1), a, b),
            "3092.0000,32.0000 3101.0000,31.5000 3106.0000,31.5000 3116.0000,32.0000")
    "#,
    );
}

#[test]
fn agent_arguments_and_waypoints_answer_as_studio_does() {
    scene(
        r#"
        floor()
        for _, spacing in {0, -1} do
            local p = service:CreatePath({WaypointSpacing = spacing})
            assert(#route(p, start, goal, 0.101) > 100, spacing)
        end
        for _, radius in {0, "2"} do
            route(service:CreatePath({AgentRadius = radius, WaypointSpacing = math.huge}), start, goal, math.huge)
        end
        local function raises(message, fn)
            local ok, why = pcall(fn)
            assert(not ok and string.find(why, message, 1, true), message .. " got " .. tostring(why))
        end
        for message, parameters in {
            ["Unable to cast string to float"] = {AgentRadius = "x"},
            ["The cost for Grass should be a number."] = {Costs = {Grass = "x"}},
        } do
            raises(message, function() service:CreatePath(parameters) end)
        end
        local wp = PathWaypoint.new(Vector3.new(1, 2, 3))
        assert(tostring(wp) == "{1, 2, 3}, Walk, ", tostring(wp))
        raises("invalid argument #1 to 'new' (Vector3 expected, got string)", function() PathWaypoint.new("x") end)
        raises("Label member of PathWaypoint is read-only and cannot be assigned to", function() wp.Label = "a" end)
    "#,
    );
}

#[test]
fn occlusion_from_a_waypoint_ignores_what_is_behind_it_unless_it_stands_on_it() {
    scene(
        r#"
        box(0, 40, 0, 80, 1, 80)
        local a, b = Vector3.new(-15, 40.5, 0), Vector3.new(15, 40.5, 0)
        for _, case in {{x = 0, from = {2, -1}}, {x = 15, from = {2, 2}}} do
            local p = service:CreatePath({AgentRadius = 1, WaypointSpacing = math.huge})
            assert(#route(p, a, b, math.huge) == 2)
            local wall = box(case.x, 44, 0, 0.2, 8, 2)
            local fresh = service:CreatePath({AgentRadius = 1, WaypointSpacing = math.huge})
            fresh:ComputeAsync(a, b)
            assert(p:CheckOcclusionAsync(1) == case.from[1], p:CheckOcclusionAsync(1))
            assert(p:CheckOcclusionAsync(2) == case.from[2], p:CheckOcclusionAsync(2))
            wall:Destroy()
            task.wait()
        end
    "#,
    );
}

#[test]
fn a_walk_around_costly_material_is_pulled_straight_outside_it() {
    scene(
        r#"
        floor()
        local patch = box(0, 40.05, 0, 8, 0.1, 16)
        patch.Material = Enum.Material.Grass
        for _, cost in { 100, math.huge } do
            local around = service:CreatePath({ WaypointSpacing = math.huge, Costs = { Grass = cost } })
            around:ComputeAsync(start, goal)
            local points = around:GetWaypoints()
            assert(around.Status == Enum.PathStatus.Success and #points == 4, #points)
            for i = 2, #points do
                local from, to = points[i - 1].Position, points[i].Position
                for step = 0, 100 do
                    local at = from:Lerp(to, step / 100)
                    assert(math.abs(at.X) >= 4 or math.abs(at.Z) >= 8, tostring(at))
                end
            end
        end
    "#,
    );
}

#[test]
fn an_unspecified_radius_keeps_one_stud_off_a_refused_material() {
    scene(
        r#"
        floor()
        local patch = box(-8, 40.5, 0, 16, 1, 24)
        patch.Material = Enum.Material.Wood
        local inside, beside = Vector3.new(-8, 40.25, 0), Vector3.new(-2, 40.25, 0)
        local function walk(radius, from, to)
            local p = service:CreatePath({ AgentRadius = radius, AgentCanJump = false, WaypointSpacing = math.huge, Costs = { Wood = math.huge } })
            p:ComputeAsync(from, to)
            assert(p.Status == Enum.PathStatus.Success, p.Status.Name)
            local out = {}
            for _, point in p:GetWaypoints() do
                table.insert(out, tostring(point.Position))
            end
            return table.concat(out, "; ")
        end
        for _, height in { 1, 8 } do
            patch.Size = Vector3.new(16, height, 24)
            patch.Position = Vector3.new(-8, 40 + height / 2, 0)
            for _, ends in { { inside, goal }, { goal, inside }, { inside, beside } } do
                local unspecified, one, two = walk(nil, table.unpack(ends)), walk(1, table.unpack(ends)), walk(2, table.unpack(ends))
                assert(unspecified == one, unspecified .. " | " .. one)
                assert(one ~= two, one)
            end
        end
    "#,
    );
}

#[test]
fn a_walk_around_a_refused_material_turns_at_its_far_corner() {
    scene(
        r#"
        floor()
        local patch = box(-8, 40.5, 0, 16, 1, 24)
        patch.Material = Enum.Material.Wood
        local inside = Vector3.new(-8, 40.25, 0)
        for _, radius in { 0, 1, 2, 4 } do
            local r = if radius == 0 then 1 else radius
            for _, ends in { { inside, goal, 3 }, { goal, inside, 2 } } do
                local p = service:CreatePath({ AgentRadius = if radius == 0 then nil else radius, AgentCanJump = false, WaypointSpacing = math.huge, Costs = { Wood = math.huge } })
                p:ComputeAsync(ends[1], ends[2])
                local points = p:GetWaypoints()
                assert(p.Status == Enum.PathStatus.Success and #points == 4, #points)
                local at = points[ends[3]].Position
                local out = Vector2.new(at.X, math.abs(at.Z) - 12)
                assert(at.X > 0 and out.Y > 0 and math.abs(out.Magnitude - r - 0.5) < 0.05, radius .. " " .. tostring(at))
            end
        end
    "#,
    );
}

#[test]
fn a_tall_part_elsewhere_does_not_open_a_refused_material() {
    scene(
        r#"
        floor()
        local patch = box(-8, 40.5, 0, 16, 1, 24)
        patch.Material = Enum.Material.Wood
        local inside = Vector3.new(-8, 40.25, 0)
        local function walk()
            local p = service:CreatePath({ AgentCanJump = false, WaypointSpacing = math.huge, Costs = { Wood = math.huge } })
            p:ComputeAsync(inside, goal)
            local out = {}
            for _, point in p:GetWaypoints() do
                table.insert(out, string.format("%.2f %.2f", point.Position.X, point.Position.Z))
            end
            return p.Status.Name .. " " .. table.concat(out, "; ")
        end
        local alone = walk()
        for _, at in { Vector3.new(0, 40, 30), Vector3.new(-14, 41, 10) } do
            for _, height in { 2, 8 } do
                local other = box(at.X, at.Y + height / 2, at.Z, 1, height, 1)
                local beside = walk()
                assert(beside == alone, tostring(at) .. " " .. height .. ": " .. beside .. " | " .. alone)
                other:Destroy()
            end
        end
    "#,
    );
}
