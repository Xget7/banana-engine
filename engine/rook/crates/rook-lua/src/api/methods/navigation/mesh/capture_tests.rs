use crate::Runtime;
use crate::runtime::scheduler::{Clock, Queue};
use rook_dom::Dom;

const CAPTURES: &str = include_str!("captures.luau");
const JUMPS: &str = include_str!("jumps.luau");
const GAPS: &str = include_str!("gaps.luau");
const TAKEOFFS: &str = include_str!("takeoffs.luau");
const STRIPS: &str = include_str!("strips.luau");
const ROUTES: &str = include_str!("routes.luau");

const FRAMES: usize = 30;

const REPLAY: &str = r#"
local service = game:GetService("PathfindingService")
local scene = captures[NAME]
local place = "%." .. (scene.digits or 4) .. "f"
place = table.concat({ place, place, place }, ",")
for _, b in scene.boxes do
    local part = Instance.new("Part")
    part.Anchored = true
    part.Size = Vector3.new(b[4], b[5], b[6])
    part.CFrame = CFrame.new(b[1], b[2], b[3]) * CFrame.Angles(0, math.rad(b[7] or 0), 0)
    part.Parent = workspace
end
for i, q in scene.queries do
    local path = service:CreatePath({
        AgentRadius = q.radius,
        AgentHeight = q.height,
        AgentCanJump = q.jump or false,
        WaypointSpacing = q.spacing or math.huge,
    })
    path:ComputeAsync(Vector3.new(table.unpack(q.a)), Vector3.new(table.unpack(q.b)))
    local points = {}
    for _, waypoint in path:GetWaypoints() do
        local p = waypoint.Position
        local text = string.format(place, p.X, p.Y, p.Z)
        text = text:gsub("%-(0%.0000)", "%1")
        if waypoint.Action == Enum.PathWaypointAction.Jump then
            text ..= " Jump"
        end
        table.insert(points, text)
    end
    local found = path.Status.Name .. " " .. table.concat(points, "|")
    local expected = q.status .. " " .. table.concat(q.points, "|")
    if found ~= expected then
        print(NAME, i, "found", found, "expected", expected)
    end
end
print("done")
"#;

fn replay(names: &[&str]) {
    replay_from(CAPTURES, names);
}

fn replay_from(captures: &str, names: &[&str]) {
    for name in names {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        let script = format!(
            "local captures = (function() {captures} end)()\nlocal NAME = \"{name}\"\n{REPLAY}"
        );
        rt.run_source("Workspace.Script", &script, None).unwrap();
        for _ in 0..FRAMES {
            rt.world_mut().scheduler.begin_frame();
            rt.resume_due(Queue::Legacy);
            rt.resume_due(Queue::Task);
        }
        let log: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
        assert_eq!(log, ["done"], "{name}");
    }
}

#[test]
fn doorways_admit_agents_by_width_and_headroom() {
    replay(&[
        "doors/c5g2t1",
        "doors/c5g3t2",
        "doors/c7g4t5",
        "doors/c9g8t2",
    ]);
}

#[test]
fn tile_seam_corners_leave_the_mesh() {
    replay(&[
        "holdout-blind/pillars2",
        "holdout-blind/pillars0",
        "holdout-blind2/aligned1",
    ]);
}

#[test]
fn turned_blocks_cover_cells_inside_their_own_faces() {
    replay(&[
        "holdout-blind/yawed7",
        "holdout-blind/yawed0",
        "holdout-blind2/turned7",
    ]);
}

#[test]
fn narrow_portals_close_between_walls_and_seams() {
    replay(&[
        "holdout-blind/yawed2",
        "learn3/gate1",
        "learn3/gate2",
        "learn3/gate3",
        "holdout-blind2/gate0",
        "holdout-blind2/gate1",
    ]);
}

#[test]
fn jumping_agents_walk_the_strip_between_a_block_and_tile_seams() {
    replay_from(STRIPS, &["strip/w60h32"]);
}

#[test]
fn turned_floors_simplify_against_their_tile() {
    replay(&[
        "holdout-blind/slab0_23",
        "holdout-blind2/slab3_57",
        "learn5/y7_45",
        "learn2/yaw45_6",
        "learn2/yaw30_10",
        "learn5/y2_20",
    ]);
}

#[test]
fn corners_shift_by_radius_and_fall_back_inside() {
    replay(&[
        "learn3/pilsq",
        "holdout-blind/corners0",
        "holdout-blind2/aligned7",
        "learn3/sideneck",
        "holdout-blind2/turned5",
        "holdout-blind/yawed6",
    ]);
}

#[test]
fn endpoints_reach_the_nearest_floor_within_range() {
    replay(&["learn2/farX", "learn2/farHigh", "learn/outX"]);
}

#[test]
fn roof_height_and_steps_gate_the_floor() {
    replay(&[
        "learn6/h4.5",
        "learn6/h5",
        "learn6/h6",
        "learn/roof45",
        "learn/roof5",
        "learn/low",
    ]);
}

#[test]
fn an_isolated_lintel_closes_above_its_clearance() {
    replay(&["world-live12/lintel"]);
}

#[test]
fn low_ceilings_split_the_floor_for_taller_agents() {
    replay(&[
        "doors/c4g2t2",
        "doors/c4g3t2",
        "holdout-low/table0",
        "holdout-low/beam1",
        "holdout-low/table6",
    ]);
}

#[test]
fn low_doorways_open_beside_tile_seams() {
    replay(&[
        "holdout-low/doorway2",
        "holdout-low/doorway8",
        "holdout-low/doorway14",
    ]);
}

#[test]
fn a_start_in_a_wall_pocket_reaches_the_floor() {
    replay(&["holdout-blind2/turned3"]);
}

#[test]
fn turned_blocks_close_gaps_narrower_than_the_agent() {
    replay(&["world-live12/yaw31", "world-live12/yaw45"]);
}

#[test]
fn corners_slide_along_the_floor_beside_turned_blocks() {
    replay(&["world-live12/yaw66"]);
}

#[test]
fn small_regions_join_their_neighbors() {
    replay(&[
        "world-live12/yaw79",
        "holdout-blind/pillars5",
        "holdout-blind2/turned4",
        "holdout-low/table3",
    ]);
}

#[test]
fn turned_blocks_open_gaps_as_wide_as_the_agent() {
    replay(&["world-live12/course"]);
}

#[test]
fn jumps_and_detours_share_one_search() {
    replay_from(
        JUMPS,
        &[
            "choice/rise2",
            "choice/rise6",
            "ends/lower",
            "ends/both",
            "ends/upper",
        ],
    );
}

#[test]
fn jumps_beside_a_doorway_follow_the_portals() {
    replay_from(
        JUMPS,
        &[
            "doorway/door2-w1.5",
            "doorway/door2-w3",
            "doorway/door3-w1.5",
            "doorway/door3-w3",
            "doors/w2-s44",
            "doors/w4-s44",
            "doors/w2-s60",
            "doors/w5-s56",
        ],
    );
}

#[test]
fn thick_walls_are_mounted_and_left_on_separate_lanes() {
    replay_from(
        JUMPS,
        &[
            "shape/thick3",
            "shape/thick4",
            "thick/thick5-rise2",
            "thick/thick5-rise5",
            "thick/thick7-rise2",
            "thick/thick7-rise5",
            "thick/thick10-rise2",
            "thick/thick10-rise5",
        ],
    );
}

#[test]
fn raised_and_sunken_walls_choose_between_one_and_two_jumps() {
    replay_from(
        JUMPS,
        &[
            "stack/raised2",
            "stack/gapwall",
            "stack/beam3",
            "stack/steps",
            "stack/two",
        ],
    );
}

#[test]
fn a_low_pillar_on_a_tile_seam_is_mounted_and_walked_off() {
    replay_from(JUMPS, &["pillar/pillar2", "pillar/pillar4"]);
}

#[test]
fn a_low_pillar_away_from_a_seam_is_walked_around() {
    replay_from(GAPS, &["around/pil2", "around/pil4"]);
}

#[test]
fn equal_lanes_follow_the_floor_outline() {
    replay_from(
        JUMPS,
        &["lanes/depth9", "axis/z-x", "axis/stepped", "short/depth7"],
    );
}

#[test]
fn separate_platforms_are_joined_by_jumps_up_to_six_cells() {
    replay_from(
        GAPS,
        &[
            "gap/2", "gap/4", "gap/4.5", "gap/5", "gap/5.5", "gap/6", "gap/6.5", "gap/7", "gap/8",
        ],
    );
}

#[test]
fn waypoints_stop_where_a_segment_leaves_the_floor() {
    replay_from(GAPS, &["gap/0"]);
}

#[test]
fn low_ceilings_over_a_gap_push_the_jump_aside() {
    replay_from(
        GAPS,
        &[
            "ceiling/width6",
            "ceiling/width14",
            "ceiling/width64",
            "ceiling/aside6",
            "ceiling/aside14",
        ],
    );
}

#[test]
fn high_roofs_over_the_takeoff_close_one_direction() {
    replay_from(
        GAPS,
        &[
            "roof/above",
            "roof/landing",
            "roof/takeoff",
            "roof/mirrored",
        ],
    );
}

#[test]
fn starts_buried_in_a_block_leave_by_the_first_of_equal_exits() {
    replay_from(
        GAPS,
        &[
            "buried/8-2--8",
            "buried/8-2-4",
            "buried/8-6-0",
            "buried/12-2-0",
            "buried/12-10--8",
        ],
    );
}

#[test]
fn high_covers_close_hops_over_gaps_but_not_over_walls() {
    replay_from(
        TAKEOFFS,
        &[
            "cover-gap-1-h8",
            "cover-gap-1-h12",
            "cover-gap0-h12",
            "cover-gap4-h16",
            "cover-wall0-h12",
            "cover-wall1-h12",
            "cover-wall4-h16",
            "cover-wall4-h8",
        ],
    );
}

#[test]
fn jump_ends_past_the_floor_move_to_half_the_free_distance() {
    replay_from(
        TAKEOFFS,
        &[
            "ledge0.5",
            "ledge1",
            "ledge1.5",
            "ledge2.5",
            "behind0.5",
            "behind1",
            "behind1.5",
            "behind2",
        ],
    );
}

#[test]
fn landings_between_two_walls_share_a_short_floor() {
    replay_from(
        TAKEOFFS,
        &[
            "between1-r1",
            "between1-r2",
            "between2-r1",
            "between2-r2",
            "between3-r1",
            "between3-r2",
            "between4-r2",
        ],
    );
}

#[test]
fn corners_beside_a_jump_face_its_takeoff() {
    replay_from(
        TAKEOFFS,
        &["gap-roof20", "gap-roof60", "gap-wall50", "post-inside"],
    );
}

#[test]
fn equal_routes_leave_a_binary_heap_in_link_order() {
    replay_from(
        TAKEOFFS,
        &["gap-roof50", "gap-roof56", "post1", "post2", "post4"],
    );
}

#[test]
fn covers_shut_hops_only_from_the_first_cell_of_the_gap() {
    replay_from(
        ROUTES,
        &[
            "shelter-platform-h8",
            "shelter-platform-h12",
            "shelter-platform-h16",
            "shelter-first-h12",
            "shelter-first-h16",
            "shelter-second-h12",
            "shelter-second-h16",
            "shelter-middle-h8",
            "shelter-middle-h12",
            "shelter-middle-h16",
            "shelter-far-h8",
            "shelter-far-h12",
            "shelter-far-h16",
        ],
    );
}

const REFRESH: &str = r#"
local service = game:GetService("PathfindingService")
local function island(x)
    local part = Instance.new("Part")
    part.Anchored = true
    part.Size = Vector3.new(20, 1, 30)
    part.CFrame = CFrame.new(x, 99.5, 32)
    part.Parent = workspace
    return part
end
local function edge(part, x)
    part.CFrame = CFrame.new(x - 10, 99.5, 32)
end
local function landing(name)
    local path = service:CreatePath({ AgentRadius = 2, AgentHeight = 5, WaypointSpacing = math.huge })
    path:ComputeAsync(Vector3.new(-150, 100, 32), Vector3.new(-175, 100, 32))
    print(name, path:GetWaypoints()[3].Position.X)
end
island(-152.5)
local late = Instance.new("Part")
late.Anchored = true
late.Size = Vector3.new(20, 1, 30)
late.Parent = workspace
edge(late, -168.875)
landing("late-start")
edge(late, -169)
landing("late-nudge")
late:Destroy()
local back = island(-178.875)
landing("reenter-start")
edge(back, -168.9)
landing("reenter-moved")
back.Parent = nil
task.wait()
back.Parent = workspace
task.wait()
landing("reenter-back")
edge(back, -169)
landing("reenter-nudge")
"#;

#[test]
fn a_part_that_joins_the_workspace_has_its_first_move_ahead() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", REFRESH, None).unwrap();
    for _ in 0..FRAMES {
        rt.world_mut().scheduler.begin_frame();
        rt.resume_due(Queue::Legacy);
        rt.resume_due(Queue::Task);
    }
    let log: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        log,
        [
            "late-start -169",
            "late-nudge -170",
            "reenter-start -169",
            "reenter-moved -169",
            "reenter-back -169",
            "reenter-nudge -170",
        ],
    );
}

#[test]
fn mounts_need_open_headroom_over_the_landing() {
    replay_from(
        ROUTES,
        &[
            "slab3", "slab4", "slab5", "slab6", "channel3", "channel4", "channel5", "channel6",
        ],
    );
}

#[test]
fn a_two_stud_step_on_a_tile_seam_is_walked_both_ways() {
    replay_from(
        ROUTES,
        &[
            "seam-plateau",
            "seam-step2-low",
            "seam-step4-low",
            "seam-step8-low",
            "seam-step2-high",
            "seam-step4-high",
            "seam-step8-high",
        ],
    );
}

const BLANK: &str = r#"
local function box(y, sx, sy, sz, collides)
    local part = Instance.new("Part")
    part.Anchored = true
    part.CanCollide = collides
    part.Size = Vector3.new(sx, sy, sz)
    part.CFrame = CFrame.new(400, y, 400)
    part.Parent = workspace
    return part
end
box(299, 80, 2, 60, true)
local modifier = Instance.new("PathfindingModifier")
modifier.Parent = box(303, 10, 8, 30, false)
local service = game:GetService("PathfindingService")
local path = service:CreatePath({ AgentCanJump = false, WaypointSpacing = 8 })
path:ComputeAsync(Vector3.new(375, 300, 400.5), Vector3.new(425, 300, 400.5))
local waypoints = path:GetWaypoints()
print(waypoints[1].Label, waypoints[4].Position.X, "'" .. waypoints[4].Label .. "'")
"#;

#[test]
fn a_region_without_a_label_marks_its_waypoints_blank() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", BLANK, None).unwrap();
    for _ in 0..FRAMES {
        rt.world_mut().scheduler.begin_frame();
        rt.resume_due(Queue::Legacy);
        rt.resume_due(Queue::Task);
    }
    let log: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(log, ["Plastic 399 ''"]);
}
