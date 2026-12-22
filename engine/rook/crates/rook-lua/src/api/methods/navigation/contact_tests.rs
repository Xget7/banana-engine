use crate::Runtime;
use crate::runtime::scheduler::{Clock, Queue};
use rook_dom::Dom;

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
local function listen(p)
    local events = {}
    p.Blocked:Connect(function(i) table.insert(events, "B" .. i) end)
    p.Unblocked:Connect(function(i) table.insert(events, "U" .. i) end)
    return events
end
"#;

fn step(rt: &Runtime) {
    let dt = rt.world_mut().scheduler.begin_frame();
    rt.render_step(dt);
    rt.restyle();
    rt.resume_due(Queue::Legacy);
    rt.step_run_service_animation(dt);
    rt.step_animations(dt);
    rt.step_run_service_simulation(dt);
    let rs = rt.world().dom.find_service("RunService");
    if let Some(rs) = rs {
        rt.fire_event(rs, "Heartbeat", dt);
        rt.drain_deferred();
    }
    rt.resume_due(Queue::Task);
}

fn run(script: &str, frames: u32) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        &format!("{PRELUDE}\n{script}\nprint('done')"),
        None,
    )
    .unwrap();
    for _ in 0..frames {
        step(&rt);
    }
    rt.take_log()
        .into_iter()
        .map(|e| match e.kind {
            crate::runtime::world::MessageType::Error => format!("ERR {}", e.message),
            _ => e.message,
        })
        .collect()
}

fn scene(script: &str, frames: u32) {
    let out = run(script, frames);
    assert_eq!(out, ["done"], "\nscript:\n{script}");
}

#[test]
fn isolated_waypoint_wall_detects_silently_then_unblocks() {
    scene(
        r#"
        box(20, 2000.5, 20, 60, 1, 60)
        task.wait(0.25)
        local a, b = Vector3.new(10, 2001, 20), Vector3.new(30, 2001, 20)
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(a, b)
        assert(#p:GetWaypoints() == 6)
        local events = listen(p)
        local wall = box(18, 2007, 20, 2, 12, 26)
        assert(p:CheckOcclusionAsync(1) == -1)
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == 3)
        assert(table.concat(events, ",") == "")
        wall.Parent = nil
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "U3,U4")
    "#,
        120,
    );
}

#[test]
fn isolated_between_wall_detects_silently_then_unblocks() {
    scene(
        r#"
        box(84, 2000.5, 20, 60, 1, 60)
        task.wait(0.25)
        local a, b = Vector3.new(74, 2001, 20), Vector3.new(94, 2001, 20)
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(a, b)
        assert(#p:GetWaypoints() == 6)
        local events = listen(p)
        local wall = box(84, 2007, 20, 2, 12, 26)
        assert(p:CheckOcclusionAsync(1) == -1)
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == 4)
        assert(table.concat(events, ",") == "")
        wall.Parent = nil
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "U4")
    "#,
        120,
    );
}

#[test]
fn crossing_one_grid_line_still_reports_the_between_wall() {
    scene(
        r#"
        box(64, 2000, 20, 60, 1, 60)
        task.wait(0.25)
        local a, b = Vector3.new(54, 2000.5, 20), Vector3.new(74, 2000.5, 20)
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(a, b)
        assert(#p:GetWaypoints() == 6)
        local events = listen(p)
        local wall = box(64, 2006.5, 20, 2, 12, 26)
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == 4)
        assert(table.concat(events, ",") == "")
        wall.Parent = nil
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "U4")
    "#,
        120,
    );
}

#[test]
fn between_wall_at_grid_intersection_waits_for_overlapping_recompute() {
    scene(
        r#"
        box(0, 2000, 0, 60, 1, 60)
        task.wait(0.25)
        local a, b = Vector3.new(-10, 2000.5, 0), Vector3.new(10, 2000.5, 0)
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(a, b)
        assert(#p:GetWaypoints() == 6)
        local events = listen(p)
        local wall = box(0, 2006.5, 0, 2, 12, 26)
        assert(p:CheckOcclusionAsync(1) == -1)
        task.wait(0.75)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "")
        local fresh = service:CreatePath({WaypointSpacing = 4})
        fresh:ComputeAsync(a, b)
        assert(p:CheckOcclusionAsync(1) == 4)
        assert(table.concat(events, ",") == "B4")
        wall.Parent = nil
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "B4,U4")
        wall.Parent = workspace
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == 4)
        assert(table.concat(events, ",") == "B4,U4,B4")
    "#,
        200,
    );
}

#[test]
fn integral_portal_waypoint_at_grid_intersection_detects_silently() {
    scene(
        r#"
        box(0, 2000.5, 0, 60, 1, 60)
        task.wait(0.25)
        local a, b = Vector3.new(-10, 2001, 0), Vector3.new(10, 2001, 0)
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(a, b)
        assert(#p:GetWaypoints() == 7)
        local events = listen(p)
        local wall = box(0, 2007, 0, 2, 12, 26)
        task.wait(0.75)
        assert(p:CheckOcclusionAsync(1) == 4)
        assert(table.concat(events, ",") == "")
        wall.Parent = nil
        task.wait(0.75)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "U4,U5")
        wall.Parent = workspace
        task.wait(0.75)
        assert(p:CheckOcclusionAsync(1) == 4)
        assert(table.concat(events, ",") == "U4,U5,B4,B5")
    "#,
        240,
    );
}

#[test]
fn waypoint_on_grid_line_still_reports_blocked_index() {
    scene(
        r#"
        box(192, 2000, 64, 60, 1, 60)
        task.wait(0.25)
        local a, b = Vector3.new(182, 2000.5, 64), Vector3.new(202, 2000.5, 64)
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(a, b)
        assert(#p:GetWaypoints() == 6)
        local events = listen(p)
        local wall = box(190, 2006.5, 64, 2, 12, 26)
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == 3)
        assert(table.concat(events, ",") == "")
        wall.Parent = nil
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(#events > 0)
    "#,
        120,
    );
}

#[test]
fn without_listeners_initial_wall_refresh_waits_for_recomputation() {
    scene(
        r#"
        box(20, 2000.5, 20, 60, 1, 60)
        task.wait(0.25)
        local a, b = Vector3.new(10, 2001, 20), Vector3.new(30, 2001, 20)
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(a, b)
        local wall = box(18, 2007, 20, 2, 12, 26)
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == -1)
        local fresh = service:CreatePath({WaypointSpacing = 4})
        fresh:ComputeAsync(a, b)
        assert(p:CheckOcclusionAsync(1) == 3)
        wall.Parent = nil
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == 3)
        fresh:ComputeAsync(a, b)
        assert(p:CheckOcclusionAsync(1) == -1)
    "#,
        160,
    );
}

#[test]
fn distant_obstruction_does_not_touch_an_isolated_path() {
    scene(
        r#"
        box(20, 2000.5, 20, 60, 1, 60)
        task.wait(0.25)
        local a, b = Vector3.new(10, 2001, 20), Vector3.new(30, 2001, 20)
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(a, b)
        local events = listen(p)
        local far = box(500, 2007, 500, 2, 12, 26)
        task.wait(0.5)
        far.Position = Vector3.new(520, 2007, 500)
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "")
    "#,
        140,
    );
}

#[test]
fn oversize_wall_between_waypoints_is_not_suppressed() {
    scene(
        r#"
        box(64, 2000, 44, 60, 1, 60)
        task.wait(0.25)
        local a, b = Vector3.new(54, 2000.5, 20), Vector3.new(74, 2000.5, 20)
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(a, b)
        assert(#p:GetWaypoints() == 6)
        assert(p:CheckOcclusionAsync(1) == -1)
        local events = listen(p)
        local wall = box(64, 2006.5, 40, 2, 12, 50)
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == 4)
        assert(table.concat(events, ",") == "")
        wall.Parent = nil
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "U4")
    "#,
        160,
    );
}

#[test]
fn support_gap_between_waypoints_is_not_suppressed() {
    scene(
        r#"
        local floor = box(20, 2000.5, 20, 60, 1, 60)
        task.wait(0.25)
        local a, b = Vector3.new(10, 2001, 20), Vector3.new(30, 2001, 20)
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(a, b)
        assert(#p:GetWaypoints() == 6)
        assert(p:CheckOcclusionAsync(1) == -1)
        local events = listen(p)
        floor.Parent = nil
        box(0, 2000.5, 20, 38, 1, 60)
        box(40, 2000.5, 20, 38, 1, 60)
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == 4)
        assert(table.concat(events, ",") == "")
    "#,
        120,
    );
}

#[test]
fn route_crossings_use_the_segment_location() {
    scene(
        r#"
        box(64, 2000, 64, 60, 1, 60)
        task.wait(0.25)
        local p = service:CreatePath({WaypointSpacing = 4})
        p:ComputeAsync(Vector3.new(74,2000.5,60),Vector3.new(54,2000.5,60))
        local events = listen(p)
        local wall = box(64,2006.5,60,2,12,26)
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == 4 and #events == 0)
        wall.Parent = nil
        task.wait(0.5)
        assert(table.concat(events,",") == "U4")
        local vertical = service:CreatePath({WaypointSpacing = 4})
        vertical:ComputeAsync(Vector3.new(64,2001,54),Vector3.new(64,2001,74))
        local changes = listen(vertical)
        box(64,2006.5,64,26,12,2)
        task.wait(0.5)
        assert(vertical:CheckOcclusionAsync(1) == 4 and #changes == 0)
        assert(p:CheckOcclusionAsync(1) == -1)
    "#,
        150,
    );
}

fn wall_across_a_tile_line(z: f32, depth: f32, checked: i32, events: &str) {
    scene(
        &format!(
            r#"
        box(64, 2000, {z}, 60, 1, 60)
        task.wait(0.25)
        local p = service:CreatePath({{WaypointSpacing = 4}})
        p:ComputeAsync(Vector3.new(54, 2000.5, {z}), Vector3.new(74, 2000.5, {z}))
        assert(#p:GetWaypoints() == 6)
        local events = listen(p)
        local wall = box(64, 2006.5, {z}, 2, 12, {depth})
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == {checked})
        assert(#events == 0)
        wall.Parent = nil
        task.wait(0.5)
        assert(p:CheckOcclusionAsync(1) == -1)
        assert(table.concat(events, ",") == "{events}")
    "#
        ),
        120,
    );
}

#[test]
fn walls_beside_a_tile_corner_stay_unreported() {
    for (z, depth) in [
        (63.0, 2.0),
        (63.0, 4.0),
        (63.0, 8.0),
        (63.0, 26.0),
        (64.25, 26.0),
    ] {
        wall_across_a_tile_line(z, depth, -1, "");
    }
}

#[test]
fn walls_away_from_a_tile_corner_are_reported() {
    for z in [20.0, 60.0] {
        wall_across_a_tile_line(z, 26.0, 4, "U4");
    }
}
