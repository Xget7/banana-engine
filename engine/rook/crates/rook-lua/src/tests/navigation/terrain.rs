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

#[test]
fn terrain_dug_while_a_path_is_first_searched_still_blocks_it() {
    scene(
        PRELUDE,
        r#"
        fill(-128, 128, -8, 0, -128, 128, Enum.Material.Grass)
        local path = service:CreatePath({ AgentCanJump = false })
        local blocked = 0
        path.Blocked:Connect(function() blocked += 1 end)
        task.wait(1)
        local answered = false
        task.spawn(function()
            path:ComputeAsync(Vector3.new(-24, 3, 0), Vector3.new(24, 3, 0))
            answered = true
        end)
        task.wait()
        assert(not answered, "answered early")
        fill(-4, 4, -8, 0, -128, 128, Enum.Material.Air)
        task.wait(3)
        assert(path.Status == Enum.PathStatus.Success and blocked > 0, "not blocked")
        "#,
        600,
    );
}

#[test]
fn a_part_floor_over_terrain_keeps_its_jumps_unless_terrain_cuts_it() {
    scene(
        PRELUDE,
        r#"
        local function part(x0, x1, y0, y1, z0, z1)
            local made = Instance.new("Part")
            made.Anchored = true
            made.Size = Vector3.new(x1 - x0, y1 - y0, z1 - z0)
            made.Position = Vector3.new((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2)
            made.Parent = workspace
            return made
        end
        fill(-32, 32, -8, 0, -24, 24, Enum.Material.Grass)
        part(-24, 0, 3, 4, -8, 8)
        local upper = part(0, 24, 3, 8, -8, 8)
        local function status(jump, height)
            local path = service:CreatePath({ AgentCanJump = jump })
            path:ComputeAsync(Vector3.new(-16, 7, 0), Vector3.new(16, height + 3, 0))
            return path.Status, path
        end
        assert(status(true, 8) == Enum.PathStatus.Success, "jump")
        upper.Size = Vector3.new(24, 1, 16)
        upper.Position = Vector3.new(12, 3.5, 0)
        assert(status(false, 4) == Enum.PathStatus.Success, "flat")
        fill(6, 10, 0, 12, -24, 24, Enum.Material.Rock)
        local cut = status(false, 4)
        assert(cut == Enum.PathStatus.NoPath, "through rock " .. tostring(cut))
        "#,
        600,
    );
}

#[test]
fn a_part_path_is_blocked_and_cleared_by_terrain_changed_after_it() {
    scene(
        PRELUDE,
        r#"
        local floor = Instance.new("Part")
        floor.Anchored = true
        floor.Size = Vector3.new(48, 1, 16)
        floor.Position = Vector3.new(0, 3.5, 0)
        floor.Parent = workspace
        fill(-32, 32, -8, 0, -24, 24, Enum.Material.Grass)
        task.wait(1)
        local path = service:CreatePath({ AgentCanJump = false })
        path:ComputeAsync(Vector3.new(-16, 7, 0), Vector3.new(16, 7, 0))
        assert(path.Status == Enum.PathStatus.Success, "no path")
        local blocked, unblocked = 0, 0
        path.Blocked:Connect(function() blocked += 1 end)
        path.Unblocked:Connect(function() unblocked += 1 end)
        task.wait(1)
        fill(-4, 4, 4, 16, 16, 24, Enum.Material.Rock)
        task.wait(1)
        assert(blocked == 0, "blocked by terrain beside it")
        fill(-4, 4, 4, 16, -8, 8, Enum.Material.Rock)
        task.wait(1)
        assert(blocked > 0, "not blocked")
        assert(path:CheckOcclusionAsync(1) ~= -1, "not occluded")
        fill(-4, 4, 4, 16, -8, 8, Enum.Material.Air)
        task.wait(1)
        assert(unblocked == blocked, "not cleared " .. blocked .. " " .. unblocked)
        assert(path:CheckOcclusionAsync(1) == -1, "still occluded")
        "#,
        900,
    );
}
