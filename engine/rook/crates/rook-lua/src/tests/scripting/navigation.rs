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
    local function route(p, a, b, spacing)
        p:ComputeAsync(a, b)
        assert(p.Status == Enum.PathStatus.Success)
        local points = p:GetWaypoints()
        assert(points[1].Position == a and points[#points].Position == b)
        for i, wp in points do
            assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "")
            if i > 1 then
                local d = (wp.Position - points[i - 1].Position).Magnitude
                assert(d > 0 and d <= (spacing or 4) + 0.001)
            end
        end
        return points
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
fn scene(script: &str) {
    expect(&format!("{SCENE}\n{script}\nprint('done')"), 80, &["done"]);
}

#[test]
fn an_open_route_is_a_straight_line() {
    scene(
        r#"
        floor()
        for _, p in {path, service:CreatePath()} do
            local points = route(p, start, goal)
            assert(#points > 2)
            for i, wp in points do
                assert(wp.Position.Y == 40 and wp.Position.Z == 0)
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
        assert(not pcall(function() service:ComputeRawPathAsync(start, goal, 513) end))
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
        floor()
        local p = service:CreatePath({AgentRadius = 1, WaypointSpacing = math.huge})
        assert(#route(p, start, goal, math.huge) == 2)
        local wall = box(0, 44, 0, 0.2, 8, 2)
        assert(p:CheckOcclusionAsync(1) == 2)
        assert(p:CheckOcclusionAsync(0) == 2)
        assert(not pcall(function() p:CheckOcclusionAsync(-1) end))
        assert(not pcall(function() p:CheckOcclusionAsync(3) end))
        wall:Destroy()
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
        assert(table.concat(events, ",") == "B1,B2")
        wall.Name = "Renamed"
        task.wait()
        assert(path:CheckOcclusionAsync(1) == 1 and path:CheckOcclusionAsync(3) == -1)
        wall.Position = Vector3.new(-15, 44, 20)
        task.wait()
        assert(table.concat(events, ",") == "B1,B2,U1,U2")
        assert(path:CheckOcclusionAsync(1) == -1)
        task.wait()
        assert(#events == 4)
    "#,
    );
}

#[test]
fn middle_segment_events_survive_changes_and_cleanup() {
    scene(
        r#"
        floor()
        local p = service:CreatePath({AgentRadius = 1, WaypointSpacing = math.huge})
        route(p, start, goal, math.huge)
        local events = listen(p)
        local wall = box(0, 44, 0, 0.2, 8, 2)
        task.wait()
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
        box(-15, 44, 0, 2, 8, 2)
        task.wait()
        task.wait()
        assert(#events == 1 and events[1] == 1)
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
        right.Position += Vector3.new(0.1, 0, 0)
        task.wait()
        assert(#events > 0)
        noPath(path, start, goal)
    "#,
    );
}
