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
                        projected = projected or math.abs(distance) <= 0.001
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
        for i = 2, #points do
            local a, b = points[i-1].Position, points[i].Position
            -- Check the whole crossing of the expanded wall, including its corners.
            for _, x in {-3, 0, 3} do
                if a.X <= x and x <= b.X and b.X > a.X then
                    assert(math.abs(a:Lerp(b, (x - a.X) / (b.X - a.X)).Z) >= 21.999)
                end
            end
        end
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
fn clearance_respects_radius_and_height() {
    scene(
        r#"
        floor()
        for _, sign in {-1, 1} do box(0, 44, sign * 21.5, 2, 8, 40) end
        local small = service:CreatePath({AgentRadius = 1, AgentHeight = 3})
        route(small, start, goal)
        noPath(path, start, goal)
        box(0, 45, 0, 2, 2, 5)
        noPath(service:CreatePath({AgentRadius = 1, AgentHeight = 5}), start, goal)
        route(small, start, goal)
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
            local points = route(p, start, goal)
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
fn a_path_to_the_same_point_is_trivial() {
    scene(
        r#"
        floor()
        assert(#route(path, start, start) == 1)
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
        for _, bad in {0/0, -1, 0, -math.huge} do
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
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
    assert_eq!(rt.world().navigation.ids().count(), 3);
    collect();
    assert_eq!(rt.world().navigation.ids().count(), 2);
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
    assert_eq!(rt.world().navigation.ids().count(), 0);
    assert!(rt.take_log().is_empty());
}

#[test]
fn rotated_floor_bounds_cannot_support_a_walk_through_air() {
    scene(
        r#"
        local bridge = box(0, 39.5, 0, 60, 1, 8)
        bridge.CFrame = CFrame.new(0, 39.5, 0) * CFrame.Angles(0, math.pi/4, 0)
        noPath(path, start, goal)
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
        local blocked = path:CheckOcclusionAsync(1)
        assert(blocked > 0 and #events == 0)
        fresh:ComputeAsync(start, goal)
        assert(path:CheckOcclusionAsync(1) == blocked and #events == 0)
        right.Position -= Vector3.new(0.1, 0, 0)
        task.wait()
        assert(events[1] == "U" .. blocked)
        right.Position += Vector3.new(0.1, 0, 0)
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
        local floor = box(0, 1999.5, 0, 60, 1, 60)
        local p = service:CreatePath({WaypointSpacing = 8})
        local heights = {
            1999, 1999.1, 1999.5, 1999.9, 2000, 2000.01,
            2000.25, 2000.5, 2000.75, 2000.99, 2001, 2001.01,
            2001.5, 2002, 2002.25,
        }
        for _, top in heights do
            floor.Position = Vector3.new(0, top - 0.5, 0)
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
fn unsafe_portals_fall_back_to_the_original_route() {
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
        assert(#points == 6)
        for _, wp in points do assert(math.abs(wp.Position.Z) <= 0.001) end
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
fn query_endpoint_height_controls_portal_parity() {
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
        local points = compute(a, b, 2001)
        assert(has(points, 0, 2001, 1.5))
        straight(compute(b, a, 2001), 0)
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
            for i = 2, #points do
                local a, b = points[i - 1].Position, points[i].Position
                for _, x in {-3, 0, 3} do
                    if a.X <= x and x <= b.X and b.X > a.X then
                        assert(math.abs(a:Lerp(b, (x - a.X) / (b.X - a.X)).Z) >= 21.999)
                    end
                end
            end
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
            assert(#points >= 4, "count " .. #points)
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
                    assert(math.sqrt(dx * dx + dz * dz) >= 1.998, i .. " clearance " .. tostring(q))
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
                assert(#points >= 4, "count " .. #points)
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
                        assert(math.sqrt(dx * dx + dz * dz) >= 1.998, i .. " clearance " .. tostring(q))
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
            assert(#points >= 2, "count " .. #points)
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
                    assert(math.sqrt(dx * dx + dz * dz) >= 1.998, i .. " clearance " .. tostring(q))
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
