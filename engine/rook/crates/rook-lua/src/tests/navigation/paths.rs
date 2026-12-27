use super::{scene, step};
use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::space_area::SPACE;
use rook_dom::Dom;

const PRELUDE: &str = r#"
local service = game:GetService("PathfindingService")
local function box(x, y, z, sx, sy, sz)
local part = Instance.new("Part")
part.Anchored = true
part.Size = Vector3.new(sx, sy, sz)
part.Position = Vector3.new(x, y, z)
part.Parent = workspace
return part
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
local function listen(p)
local events = {}
p.Blocked:Connect(function(i) table.insert(events, "B" .. i) end)
p.Unblocked:Connect(function(i) table.insert(events, "U" .. i) end)
return events
end
"#;

fn collect(rt: &Runtime) {
    for _ in 0..3 {
        rt.restyle();
        rt.lua().gc_collect().unwrap();
        let end = rt.world().dom.journal().end();
        rt.trim_journal(end);
    }
}

#[test]
fn collecting_every_path_keeps_the_navigation_snapshot() {
    for collecting in [false, true] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        let run = |body: &str| {
            rt.run_source("Workspace.Script", &format!("{PRELUDE}\n{body}"), None)
                .unwrap();
            for _ in 0..8 {
                step(&rt);
            }
        };
        run(r#"
            shared.left = box(-153, 1999.75, 160, 20, 1, 60)
            shared.right = box(-180, 1999.75, 160, 20, 1, 60)
            shared.status = function(shift)
                shared.left.Position = Vector3.new(-153 - shift, 1999.75, 160)
                shared.right.Position = Vector3.new(-180 - shift, 1999.75, 160)
                local path = service:CreatePath({AgentRadius = 2})
                path:ComputeAsync(
                    Vector3.new(-153 - shift, 2000.5, 160),
                    Vector3.new(-175 - shift, 2000.5, 160)
                )
                print(shift, path.Status.Name)
                path:Destroy()
            end
            shared.status(0)
            shared.status(0.5)
            shared.status(0)
            shared.status(0.03125)
        "#);
        if collecting {
            collect(&rt);
            assert_eq!(rt.world().area[SPACE].navigation.ids().count(), 0);
        }
        run("shared.status(0.03125)");
        let log: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
        assert_eq!(
            log,
            [
                "0 NoPath",
                "0.5 Success",
                "0 NoPath",
                "0.03125 NoPath",
                "0.03125 NoPath"
            ],
            "collecting {collecting}"
        );
    }
}

#[test]
fn collecting_every_path_keeps_part_changes_noted() {
    for collecting in [false, true] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        let run = |body: &str| {
            rt.run_source("Workspace.Script", &format!("{PRELUDE}\n{body}"), None)
                .unwrap();
        };
        run("service:CreatePath():Destroy()");
        step(&rt);
        if collecting {
            collect(&rt);
            assert_eq!(rt.world().area[SPACE].navigation.ids().count(), 0);
        }
        run("box(0, 0, 0, 4, 1, 4)");
        step(&rt);
        assert!(
            rt.world().area[SPACE].navigation.contacts_pending(),
            "collecting {collecting}"
        );
    }
}

#[test]
fn failed_overlapping_search_retains_obstruction_without_events() {
    scene(
        PRELUDE,
        r#"
    box(0, 100, 0, 50, 1, 16)
    local a, b = Vector3.new(-15, 100.5, 0), Vector3.new(15, 100.5, 0)
    local direct = service:CreatePath({AgentRadius = 1, AgentCanJump = false, WaypointSpacing = math.huge})
    direct:ComputeAsync(a, b)
    assert(direct.Status == Enum.PathStatus.Success, tostring(direct.Status))
    assert(#direct:GetWaypoints() == 2, tostring(#direct:GetWaypoints()))
    local events = listen(direct)
    local wall = box(0, 104.5, 0, 0.5, 8, 16)
    task.wait(0.1)
    assert(#events == 0 and direct:CheckOcclusionAsync(1) == -1)
    local refresh = service:CreatePath({AgentRadius = 1, AgentCanJump = false, WaypointSpacing = math.huge})
    refresh:ComputeAsync(a, b)
    assert(refresh.Status == Enum.PathStatus.NoPath and #refresh:GetWaypoints() == 0)
    local function retained()
        task.wait(0.1)
        assert(#events == 0, table.concat(events, ","))
        assert(direct:CheckOcclusionAsync(1) == 2)
    end
    retained()
    wall.Position += Vector3.new(0, 12, 0)
    retained()
    wall.Position -= Vector3.new(0, 12, 0)
    retained()
    wall.Name = "Same obstruction"
    retained()
    wall:Destroy()
    retained()
    refresh:ComputeAsync(a, b)
    assert(refresh.Status == Enum.PathStatus.Success, tostring(refresh.Status))
    assert(#refresh:GetWaypoints() == 2, tostring(#refresh:GetWaypoints()))
    task.wait(0.1)
    assert(direct:CheckOcclusionAsync(1) == -1)
    assert(#events == 1 and events[1] == "U2", table.concat(events, ","))
    direct:ComputeAsync(a, b)
    assert(direct.Status == Enum.PathStatus.Success, tostring(direct.Status))
    task.wait(0.1)
    assert(direct:CheckOcclusionAsync(1) == -1)
    assert(#events == 1 and events[1] == "U2", table.concat(events, ","))
"#,
        220,
    );
}

#[test]
fn overlapping_search_past_the_floor_ends_at_its_edge() {
    scene(
        PRELUDE,
        r#"
    box(0, 40, 20, 80, 1, 80)
    local a, b = Vector3.new(-15, 40.5, 20), Vector3.new(15, 40.5, 20)
    local p = service:CreatePath({AgentRadius = 1, WaypointSpacing = 4})
    p:ComputeAsync(a, b)
    assert(p.Status == Enum.PathStatus.Success)
    assert_route(p:GetWaypoints(), {
        "-15.0000,41.0000,20.0000", "-11.0000,41.0000,20.0000", "-7.0000,41.0000,20.0000",
        "-3.0000,41.0000,20.0000", "1.0000,41.0000,20.0000", "5.0000,41.0000,20.0000",
        "9.0000,41.0000,20.0000", "13.0000,41.0000,20.0000", "15.0000,41.0000,20.0000",
    })
    box(0, 44, 20, 2, 8, 26)
    task.wait(0.25)
    local q = service:CreatePath({AgentRadius = 1, WaypointSpacing = 4})
    q:ComputeAsync(a, Vector3.new(15, 40.5, 70))
    assert(q.Status == Enum.PathStatus.Success)
    assert_route(q:GetWaypoints(), {
        "-15.0000,41.0000,20.0000", "-12.6000,41.0000,23.2000", "-10.2000,41.0000,26.4000",
        "-7.8000,41.0000,29.6000", "-5.4000,41.0000,32.8000", "-3.0000,41.0000,36.0000",
        "-0.6000,41.0000,39.2000", "1.8000,41.0000,42.4000", "4.2000,41.0000,45.6000",
        "6.6000,41.0000,48.8000", "9.0000,41.0000,52.0000", "11.4000,41.0000,55.2000",
        "13.8000,41.0000,58.4000", "15.0000,41.0000,60.0000",
    })
"#,
        160,
    );
}
