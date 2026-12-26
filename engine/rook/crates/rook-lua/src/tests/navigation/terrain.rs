use super::run_in;
use rook_dom::Dom;

fn scene(prelude: &str, script: &str, frames: u32) {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let terrain = dom.create_by_name("Terrain").unwrap();
    dom.set_name(terrain, "Terrain".to_string()).unwrap();
    dom.set_parent(terrain, Some(workspace)).unwrap();
    let out = run_in(dom, prelude, script, frames);
    assert_eq!(out, ["done"], "\nscript:\n{script}");
}

const PRELUDE: &str = r#"
local service = game:GetService("PathfindingService")
local terrain = workspace.Terrain
local function fill(x0, x1, y0, y1, z0, z1, material)
terrain:FillBlock(
    CFrame.new((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2),
    Vector3.new(x1 - x0, y1 - y0, z1 - z0),
    material
)
end
local function compute(costs)
local path = service:CreatePath({ AgentCanJump = false, WaypointSpacing = math.huge, Costs = costs })
path:ComputeAsync(Vector3.new(-24, 3, 0), Vector3.new(24, 3, 0))
return path
end
local function widest(path)
local z = 0
for _, point in path:GetWaypoints() do
    z = math.max(z, math.abs(point.Position.Z))
end
return z
end
"#;

#[test]
fn paths_walk_terrain_and_go_around_what_it_raises_or_refuses() {
    scene(
        PRELUDE,
        r#"
        local rows = {
            { "flat", function() end, {}, Enum.PathStatus.Success, 0, 2 },
            {
                "wall",
                function() fill(-4, 4, 0, 16, -24, 8, Enum.Material.Rock) end,
                {},
                Enum.PathStatus.Success,
                8,
                24,
            },
            {
                "refused material",
                function() fill(-8, 8, -8, 0, -12, 12, Enum.Material.Sand) end,
                { Sand = math.huge },
                Enum.PathStatus.Success,
                12,
                24,
            },
            {
                "refused water",
                function()
                    fill(-8, 8, -8, 0, -24, 24, Enum.Material.Air)
                    fill(-8, 8, -8, 0, -24, 24, Enum.Material.Water)
                end,
                { Water = math.huge },
                Enum.PathStatus.NoPath,
                0,
                0,
            },
        }
        for _, row in rows do
            local name, shape, costs, status, least, most = table.unpack(row)
            terrain:Clear()
            fill(-32, 32, -8, 0, -24, 24, Enum.Material.Grass)
            shape()
            local path = compute(costs)
            assert(path.Status == status, name .. " " .. tostring(path.Status))
            local z = widest(path)
            assert(z >= least and z <= most, name .. " " .. z)
        end
        "#,
        600,
    );
}

#[test]
fn a_path_over_terrain_is_blocked_by_terrain_raised_across_it() {
    scene(
        PRELUDE,
        r#"
        fill(-32, 32, -8, 0, -24, 24, Enum.Material.Grass)
        local path = compute({})
        local other = compute({})
        local blocked = 0
        path.Blocked:Connect(function() blocked += 1 end)
        task.wait(0.1)
        assert(blocked == 0, "blocked at once")
        compute({})
        assert(path:CheckOcclusionAsync(1) == -1, "occluded by another path")
        fill(-2, 2, 0, 12, -24, 24, Enum.Material.Rock)
        task.wait(3)
        assert(blocked > 0, "not blocked")
        assert(path:CheckOcclusionAsync(1) ~= -1, "not occluded")
        "#,
        600,
    );
}

#[test]
fn a_first_search_over_terrain_is_prepared_over_frames_and_resumes_only_a_live_caller() {
    scene(
        PRELUDE,
        r#"
        fill(-32, 32, -8, 0, -24, 24, Enum.Material.Grass)
        local frame = 0
        game:GetService("RunService").Heartbeat:Connect(function() frame += 1 end)
        local answered, resumed = 0, false
        local function ask()
            local from = frame
            assert(compute({}).Status == Enum.PathStatus.Success)
            answered += 1
            return frame - from
        end
        local cancelled = task.spawn(function()
            compute({ Grass = 2 })
            resumed = true
        end)
        task.cancel(cancelled)
        local other
        task.spawn(function() other = ask() end)
        local first = ask()
        assert(first > 1, "first " .. first)
        assert(ask() <= 1, "repeated")
        task.wait(1)
        assert(answered == 3 and other > 1 and not resumed, answered)
        "#,
        600,
    );
}

#[test]
fn terrain_dug_while_a_path_is_being_checked_still_blocks_it() {
    scene(
        PRELUDE,
        r#"
        fill(-128, 128, -8, 0, -128, 128, Enum.Material.Grass)
        local path = compute({})
        local blocked = 0
        path.Blocked:Connect(function() blocked += 1 end)
        fill(-128, 128, -24, -16, -128, 128, Enum.Material.Grass)
        task.wait()
        fill(-4, 4, -8, 0, -128, 128, Enum.Material.Air)
        task.wait(3)
        assert(blocked > 0, "not blocked")
        "#,
        600,
    );
}
