use crate::tests::*;

const SCENE: &str = r#"
    local service = game:GetService("PathfindingService")
    local Y = 100
    local function at(x, y, z)
        return Vector3.new(x, Y + y, z)
    end
    local function box(x, y, z, sx, sy, sz, props)
        local part = Instance.new("Part")
        part.Anchored = true
        part.Size = Vector3.new(sx, sy, sz)
        part.Position = at(x, y, z)
        for key, value in props or {} do
            part[key] = value
        end
        part.Parent = workspace
        return part
    end
    local function modify(part, props)
        local modifier = Instance.new("PathfindingModifier")
        for key, value in props do
            modifier[key] = value
        end
        modifier.Parent = part
        return modifier
    end
    local function attach(part, x, y, z)
        local attachment = Instance.new("Attachment")
        attachment.Parent = part
        attachment.WorldPosition = at(x, y, z)
        return attachment
    end
    local function connect(a, b, props)
        local link = Instance.new("PathfindingLink")
        link.Attachment0 = a
        link.Attachment1 = b
        for key, value in props or {} do
            link[key] = value
        end
        link.Parent = workspace
        return link
    end
    local function compute(from, to, options)
        local settings = { AgentCanJump = false }
        for key, value in options or {} do
            settings[key] = value
        end
        local path = service:CreatePath(settings)
        path:ComputeAsync(from, to)
        return path.Status.Name, path:GetWaypoints(), path
    end
    local function reaches(from, to, options)
        local status, points = compute(from, to, options)
        assert(status == "Success", status)
        local last = points[#points].Position
        assert(math.abs(last.X - to.X) < 0.01 and math.abs(last.Z - to.Z) < 0.01, tostring(last))
        return points
    end
    local function fails(from, to, options)
        local status, points = compute(from, to, options)
        assert(status == "NoPath" and #points == 0, status .. " " .. #points)
    end
    local function crossing(points, x)
        for i = 2, #points do
            local a, b = points[i - 1].Position, points[i].Position
            if (a.X - x) * (b.X - x) <= 0 and a.X ~= b.X then
                return a:Lerp(b, (x - a.X) / (b.X - a.X)).Z
            end
        end
        error("never crosses " .. x)
    end
    local function customs(points)
        local found = {}
        for i, point in points do
            if point.Action == Enum.PathWaypointAction.Custom then
                table.insert(found, i)
            end
        end
        return found
    end
    local function labels(points)
        local found = {}
        for _, point in points do
            found[point.Label] = (found[point.Label] or 0) + 1
        end
        return found
    end
"#;

const FLOOR: &str = r#"
    box(0, -0.5, 0, 80, 1, 60)
    local west, east = at(-25, 0, 0.5), at(25, 0, 0.5)
"#;

const ISLANDS: &str = r#"
    local left, right = box(-40, -0.5, 0, 30, 1, 24), box(40, -0.5, 0, 30, 1, 24)
    local west, east = at(-50, 0, 0.5), at(50, 0, 0.5)
    local near, far = attach(left, -30, 0, 0.5), attach(right, 30, 0, 0.5)
"#;

#[track_caller]
fn on(setup: &str, body: &str) {
    expect(
        &format!("{SCENE}\n{setup}\n{body}\nprint('done')"),
        120,
        &["done"],
    );
}

#[test]
fn a_labelled_region_is_avoided_by_its_cost() {
    on(
        FLOOR,
        r#"
        modify(box(0, 2, 0, 10, 4, 30, { CanCollide = false }), { Label = "Danger" })
        assert(math.abs(crossing(reaches(west, east), 0)) < 3)
        for _, cost in { 20, math.huge } do
            for _, jump in { false, true } do
                local points = reaches(west, east, { AgentCanJump = jump, Costs = { Danger = cost } })
                assert(math.abs(crossing(points, 0)) >= 15, cost .. " " .. crossing(points, 0))
                assert(not labels(points).Danger)
            end
        end
        assert(math.abs(crossing(reaches(west, east, { Costs = { Other = 20 } }), 0)) < 3)
        "#,
    );
}

#[test]
fn a_region_without_a_way_around_is_crossed_unless_forbidden() {
    on(
        FLOOR,
        r#"
        modify(box(0, 2, 0, 10, 4, 60, { CanCollide = false }), { Label = "Danger" })
        for _, jump in { false, true } do
            local points = reaches(west, east, { AgentCanJump = jump, Costs = { Danger = 20 } })
            local found = labels(points)
            assert(found.Danger and found.Plastic, "labels")
            for _, point in points do
                local inside = math.abs(point.Position.X) < 5
                assert(not inside or point.Label == "Danger", tostring(point))
            end
            fails(west, east, { AgentCanJump = jump, Costs = { Danger = math.huge } })
        end
        "#,
    );
}

#[test]
fn a_forbidden_region_on_a_wide_floor_stays_closed() {
    on(
        r#"
        box(0, -0.5, 0, 1200, 1, 1200)
        modify(box(0, 2, 0, 10, 4, 1200, { CanCollide = false }), { Label = "Danger" })
        "#,
        r#"
        for _, jump in { false, true } do
            fails(at(-25, 0, 0.5), at(25, 0, 0.5), { AgentCanJump = jump, Costs = { Danger = math.huge } })
        end
        "#,
    );
}

#[test]
fn a_region_overrides_the_material_under_it() {
    on(
        r#"
        for i, material in { "Plastic", "Snow", "Plastic" } do
            box(-60 + 30 * i, -0.5, 0, 30, 1, 60, { Material = Enum.Material[material] })
        end
        local west, east = at(-25, 0, 0.5), at(25, 0, 0.5)
        "#,
        r#"
        fails(west, east, { Costs = { Snow = math.huge } })
        modify(box(0, 2, 20, 40, 4, 8, { CanCollide = false }), { Label = "Trail" })
        local points = reaches(west, east, { Costs = { Snow = math.huge } })
        assert(math.abs(crossing(points, 0) - 20) <= 4, tostring(crossing(points, 0)))
        assert(labels(points).Trail)
        "#,
    );
}

#[test]
fn a_label_on_a_solid_part_names_the_floor_on_top_of_it() {
    on(
        r#"
        box(-20, -0.5, 0, 20, 1, 60)
        box(20, -0.5, 0, 20, 1, 60)
        box(0, -0.5, 20, 20, 1, 20)
        modify(box(0, -0.5, -10, 20, 1, 40), { Label = "Danger" })
        local west, east = at(-25, 0, 0.5), at(25, 0, 0.5)
        "#,
        r#"
        assert(labels(reaches(west, east)).Danger)
        local points = reaches(west, east, { Costs = { Danger = math.huge } })
        assert(crossing(points, 0) >= 10, tostring(crossing(points, 0)))
        assert(not labels(points).Danger)
        "#,
    );
}

#[test]
fn pass_through_opens_a_solid_part_and_the_parts_it_encloses() {
    on(
        FLOOR,
        r#"
        box(0, 5, -16.5, 2, 10, 27)
        box(0, 5, 16.5, 2, 10, 27)
        local door = box(0, 5, 0, 2, 10, 6)
        fails(west, east)
        local own = modify(door, { PassThrough = true })
        assert(math.abs(crossing(reaches(west, east), 0)) < 3)
        assert(not labels(reaches(west, east))[""])
        own.PassThrough = false
        fails(west, east)
        own:Destroy()
        local around = box(0, 5, 0, 4, 10, 6, { CanCollide = false })
        fails(west, east)
        local modifier = modify(around, { PassThrough = true })
        assert(math.abs(crossing(reaches(west, east), 0)) < 3)
        modifier.Label = "Door"
        assert(labels(reaches(west, east)).Door)
        fails(west, east, { Costs = { Door = math.huge } })
        around.Position += Vector3.new(0, 0, 12)
        assert(math.abs(crossing(reaches(west, east), 0) - 12) < 3)
        "#,
    );
}

#[test]
fn modifiers_change_paths_while_the_place_runs() {
    on(
        FLOOR,
        r#"
        local costs = { Costs = { Danger = math.huge } }
        local function side()
            return math.abs(crossing(reaches(west, east, costs), 0))
        end
        assert(side() < 3)
        local region = box(0, 2, 0, 10, 4, 30, { CanCollide = false })
        local modifier = modify(region, { Label = "Danger" })
        assert(side() >= 15)
        modifier.Label = "Calm"
        assert(side() < 3)
        modifier.Label = "Danger"
        region.Size = Vector3.new(10, 4, 20)
        local narrow = side()
        assert(narrow >= 10 and narrow < 15, tostring(narrow))
        region.Position = at(0, 20, 0)
        assert(side() < 3)
        region.Position = at(0, 2, 0)
        assert(side() >= 10)
        modifier.Parent = nil
        assert(side() < 3)
        modifier.Parent = region
        assert(side() >= 10)
        region:Destroy()
        assert(side() < 3)
        "#,
    );
}

#[test]
fn a_region_works_beside_shapes_the_mesh_cannot_read() {
    on(
        FLOOR,
        r#"
        box(-15, 1, 12, 2, 2, 2, { Shape = Enum.PartType.Ball })
        modify(box(0, 2, 0, 10, 4, 30, { CanCollide = false }), { Label = "Danger" })
        for _, cost in { 20, math.huge } do
            local points = reaches(west, east, { Costs = { Danger = cost } })
            assert(math.abs(crossing(points, 0)) >= 14, cost .. " " .. crossing(points, 0))
        end
        "#,
    );
}

#[test]
fn a_link_joins_two_islands() {
    on(
        ISLANDS,
        r#"
        fails(west, east)
        connect(near, far, { Label = "Ferry" })
        for _, jump in { false, true } do
            for _, ends in { { west, east, 30 }, { east, west, -30 } } do
                local points = reaches(ends[1], ends[2], { AgentCanJump = jump })
                local found = customs(points)
                assert(#found == 1, "customs " .. #found)
                local landing, entry = points[found[1]], points[found[1] - 1]
                assert(landing.Label == "Ferry", landing.Label)
                assert(landing.Position == at(ends[3], 0, 0.5), tostring(landing.Position))
                assert(entry.Position == at(-ends[3], 0, 0.5), tostring(entry.Position))
                assert(entry.Action == Enum.PathWaypointAction.Walk and entry.Label == "Plastic")
                assert(labels(points).Ferry == 1)
            end
        end
        "#,
    );
}

#[test]
fn a_one_way_link_is_not_walked_back() {
    on(
        ISLANDS,
        r#"
        local link = connect(near, far, { IsBidirectional = false })
        assert(#customs(reaches(west, east)) == 1)
        fails(east, west)
        link.Attachment0, link.Attachment1 = far, near
        fails(west, east)
        assert(#customs(reaches(east, west)) == 1)
        link.IsBidirectional = true
        assert(#customs(reaches(west, east)) == 1)
        "#,
    );
}

#[test]
fn a_link_competes_by_its_label_cost() {
    on(
        r#"
        box(0, -0.5, 0, 80, 1, 60)
        local wall = box(0, 5, -5, 2, 10, 50)
        local west, east = at(-25, 0, -20.5), at(25, 0, -20.5)
        local a, b = attach(wall, -10, 0, -20.5), attach(wall, 10, 0, -20.5)
        "#,
        r#"
        local function used(costs)
            return #customs(reaches(west, east, { Costs = costs }))
        end
        assert(used() == 0)
        connect(a, b, { Label = "Hatch" })
        assert(used() == 1)
        assert(used({ Hatch = 2 }) == 1)
        assert(used({ Hatch = 20 }) == 0)
        assert(used({ Hatch = math.huge }) == 0)
        "#,
    );
}

#[test]
fn a_forbidden_link_leaves_no_path() {
    on(
        ISLANDS,
        r#"
        connect(near, far, { Label = "Ferry" })
        fails(west, east, { Costs = { Ferry = math.huge } })
        assert(#customs(reaches(west, east, { Costs = { Ferry = 500 } })) == 1)
        "#,
    );
}

#[test]
fn links_chain_between_levels() {
    on(
        ISLANDS,
        r#"
        local tower = box(0, 29.5, 0, 20, 1, 20)
        connect(near, attach(tower, -5, 30, 0.5), { Label = "Lift" })
        connect(attach(tower, 5, 30, 0.5), far, { Label = "Slide", IsBidirectional = false })
        local points = reaches(west, east)
        local found = customs(points)
        assert(#found == 2, "customs " .. #found)
        assert(points[found[1]].Label == "Lift" and points[found[1]].Position == at(-5, 30, 0.5))
        assert(points[found[2]].Label == "Slide" and points[found[2]].Position == at(30, 0, 0.5))
        assert(points[found[2] - 1].Position == at(5, 30, 0.5))
        fails(east, west)
        "#,
    );
}

#[test]
fn a_long_chain_of_links_is_followed_to_its_end() {
    on(
        r#"
        local count = 45
        local islands = {}
        for i = 0, count do
            islands[i] = box(i * 50, -0.5, 0, 20, 1, 20)
        end
        for i = 1, count do
            connect(attach(islands[i - 1], i * 50 - 42, 0, 0), attach(islands[i], i * 50 - 8, 0, 0))
        end
        box(count * 50 + 100, -0.5, 0, 20, 1, 20)
        "#,
        r#"
        for _, jumps in { false, true } do
            local options = { AgentCanJump = jumps }
            local first, last = at(0, 0, 0), at(count * 50, 0, 0)
            assert(#customs(reaches(first, last, options)) == count)
            assert(#customs(reaches(last, first, options)) == count)
            fails(first, at(count * 50 + 100, 0, 0), options)
        end
        "#,
    );
}

#[test]
fn a_jump_continues_from_a_link() {
    on(
        &format!(
            "{ISLANDS}{}",
            r#"
        connect(near, far)
        box(69, -0.5, 0, 20, 1, 24)
        "#
        ),
        r#"
        local beyond = at(73, 0, 0.5)
        fails(west, beyond, { AgentCanJump = false })
        local points = reaches(west, beyond, { AgentCanJump = true })
        local found = customs(points)
        assert(#found == 1)
        local jumped = false
        for i = found[1], #points do
            jumped = jumped or points[i].Action == Enum.PathWaypointAction.Jump
        end
        assert(jumped)
        "#,
    );
}

#[test]
fn a_link_end_away_from_the_floor_does_not_connect() {
    on(
        ISLANDS,
        r#"
        connect(near, far)
        local function works()
            return (compute(west, east)) == "Success"
        end
        assert(works())
        near.WorldPosition = at(-24, 0, 0.5)
        assert(not works())
        near.WorldPosition = at(-30, 4, 0.5)
        assert(not works())
        near.WorldPosition = at(-30, 0, 0.5)
        assert(works())
        "#,
    );
}

#[test]
fn links_change_paths_while_the_place_runs() {
    on(
        ISLANDS,
        r#"
        local link = connect(near, nil)
        fails(west, east)
        link.Attachment1 = far
        assert(#customs(reaches(west, east)) == 1)
        far.Position += Vector3.new(4, 0, 0)
        local points = reaches(west, east)
        assert(points[customs(points)[1]].Position == at(34, 0, 0.5))
        far.Parent = nil
        fails(west, east)
        far.Parent = right
        assert(#customs(reaches(west, east)) == 1)
        link.Label = "Ferry"
        assert(labels(reaches(west, east)).Ferry == 1)
        link.Parent = nil
        fails(west, east)
        link.Parent = left
        assert(#customs(reaches(west, east)) == 1)
        link:Destroy()
        fails(west, east)
        "#,
    );
}

#[test]
fn a_link_works_from_where_the_agent_stands_on_it() {
    on(
        ISLANDS,
        r#"
        connect(near, far, { Label = "Ferry" })
        local points = reaches(at(-30, 0, 0.5), at(30, 0, 0.5))
        assert(#points == 2, "count " .. #points)
        assert(points[1].Action == Enum.PathWaypointAction.Walk and points[1].Position == at(-30, 0, 0.5))
        assert(points[2].Action == Enum.PathWaypointAction.Walk and points[2].Position == at(30, 0, 0.5))
        "#,
    );
}

#[test]
fn a_link_works_beside_shapes_the_mesh_cannot_read() {
    on(
        ISLANDS,
        r#"
        box(-45, 1, 6, 2, 2, 2, { Shape = Enum.PartType.Ball })
        connect(near, far, { Label = "Ferry" })
        assert(#customs(reaches(west, east)) == 1)
        assert(#customs(reaches(east, west)) == 1)
        "#,
    );
}

#[test]
fn a_path_over_a_link_reports_only_real_obstacles() {
    on(
        ISLANDS,
        r#"
        connect(near, far, { Label = "Ferry" })
        local events = {}
        local function track()
            local _, points, path = compute(west, east)
            path.Blocked:Connect(function(index)
                table.insert(events, index)
            end)
            return path, customs(points)[1]
        end
        local path, landing = track()
        box(0, 5, 20, 2, 2, 2)
        task.wait(0.5)
        assert(path:CheckOcclusionAsync(1) == landing, "link")
        assert(path:CheckOcclusionAsync(landing) == -1, "clear")
        local wall = box(40, 5, 0, 2, 10, 24)
        task.wait(0.5)
        assert(path:CheckOcclusionAsync(landing) > landing, "wall")
        wall:Destroy()
        task.wait(0.2)
        assert(path:CheckOcclusionAsync(landing) == -1, "open")
        "#,
    );
}

#[test]
fn closing_a_pass_through_door_blocks_the_path() {
    on(
        FLOOR,
        r#"
        box(0, 5, -16.5, 2, 10, 27)
        box(0, 5, 16.5, 2, 10, 27)
        local modifier = modify(box(0, 5, 0, 2, 10, 6), { PassThrough = true })
        local _, _, path = compute(west, east)
        local blocked = 0
        path.Blocked:Connect(function() blocked += 1 end)
        box(0, 5, 100, 2, 2, 2)
        task.wait(0.5)
        assert(path:CheckOcclusionAsync(1) == -1, "open")
        modifier.PassThrough = false
        task.wait(0.5)
        assert(path:CheckOcclusionAsync(1) > 0, "closed")
        modifier.PassThrough = true
        task.wait(0.2)
        assert(path:CheckOcclusionAsync(1) == -1, "open again")
        modifier:Destroy()
        task.wait(0.2)
        assert(blocked == 1 and path:CheckOcclusionAsync(1) == -1, "kept " .. blocked)
        box(20, 0.5, 20, 1, 1, 1)
        task.wait(0.2)
        assert(blocked == 2, "blocked " .. blocked)
        "#,
    );
}

#[test]
fn the_jump_label_has_a_cost() {
    on(
        r#"
        box(-20, -0.5, 0, 36, 1, 24)
        box(20, -0.5, 0, 36, 1, 24)
        local west, east = at(-25, 0, 0.5), at(25, 0, 0.5)
        "#,
        r#"
        for _, costs in { {}, { Jump = 3 } } do
            assert(labels(reaches(west, east, { AgentCanJump = true, Costs = costs })).Jump == 1)
        end
        fails(west, east, { AgentCanJump = true, Costs = { Jump = math.huge } })
        "#,
    );
}

#[test]
fn a_dear_jump_loses_to_a_walk_around() {
    on(
        r#"
        box(-20, -0.5, 0, 36, 1, 40)
        box(20, -0.5, 0, 36, 1, 40)
        box(0, -0.5, 16, 4, 1, 8)
        "#,
        r#"
        local function jumps(costs)
            local points = reaches(at(-30, 0, 0.5), at(30, 0, 0.5), { AgentCanJump = true, Costs = costs })
            for _, point in points do
                if point.Action == Enum.PathWaypointAction.Jump then
                    return true
                end
            end
            return false
        end
        assert(jumps({ Jump = 0.1 }))
        assert(not jumps({ Jump = 10 }))
        assert(not jumps({ Jump = math.huge }))
        "#,
    );
}

#[test]
fn a_thin_slab_on_a_floor_carries_its_label_and_material() {
    on(
        FLOOR,
        r#"
        local slab = box(0, 0.1, 0, 10, 0.2, 30, { Material = Enum.Material.Grass })
        local function strays(costs)
            local points = reaches(west, east, { AgentCanJump = false, Costs = costs })
            return math.abs(crossing(points, 0)) > 14
        end
        local mark = modify(slab, { Label = "Road" })
        assert(not strays({}))
        assert(strays({ Road = 20 }))
        assert(strays({ Road = math.huge }))
        assert(not strays({ Grass = 20 }))
        assert(not strays({ Grass = math.huge }))
        mark.Label = ""
        assert(strays({ Grass = 20 }))
        mark.Parent = nil
        connect(attach(slab, 0, 0, 20), attach(slab, 0, 0, 25))
        assert(strays({ Grass = 20 }))
        assert(strays({ Grass = math.huge }))
        "#,
    );
}

#[test]
fn costs_for_absent_materials_keep_a_bent_walk() {
    on(
        r#"
        box(-30, -0.5, 0, 40, 1, 40)
        box(30, -0.5, 0, 40, 1, 40)
        box(0, -0.5, 15, 20, 1, 10)
        "#,
        r#"
        local west, east = at(-40, 0, -15), at(40, 0, -15)
        for _, costs in { {}, { Water = 20 }, { Plastic = 2 }, { Snow = math.huge } } do
            for _, jumps in { false, true } do
                reaches(west, east, { AgentCanJump = jumps, Costs = costs })
            end
        end
        "#,
    );
}

#[test]
fn a_floor_past_the_vertical_limit_has_no_path() {
    on(
        r#"
        local function lift(height)
            box(0, height - Y - 0.5, 0, 80, 1, 60)
            return Vector3.new(-25, height, 0.5), Vector3.new(25, height, 0.5)
        end
        "#,
        r#"
        local a, b = lift(65000)
        reaches(a, b)
        fails(lift(66000))
        fails(lift(-66000))
        "#,
    );
}

#[test]
fn a_jump_under_a_ceiling_measures_its_headroom_from_the_take_off_floor() {
    on(
        "",
        r#"
        box(0, -0.5, 0, 60, 1, 60)
        box(0, 1, 0, 14, 2, 14)
        local slab = box(0, 0, 0, 14, 1, 14)
        for under, mounted in { [9] = false, [10] = true, [11] = true } do
            slab.Position = at(0, 2.5 + under, 0)
            local jumps = 0
            for _, point in reaches(at(-10, 0, 0), at(10, 0, 0), { AgentCanJump = true }) do
                if point.Action == Enum.PathWaypointAction.Jump then
                    jumps += 1
                end
            end
            assert((jumps > 0) == mounted, under .. " " .. jumps)
        end
        "#,
    );
}

#[test]
fn the_larger_of_overlapping_areas_names_and_prices_the_floor() {
    for order in [
        "area(12, 'Zed') area(8, 'Abc')",
        "area(8, 'Abc') area(12, 'Zed')",
    ] {
        on(
            FLOOR,
            &format!(
                r#"
                local function area(size, label)
                    modify(box(0, 3, 0, size, 8, size, {{ CanCollide = false }}), {{ Label = label }})
                end
                {order}
                local seen = labels(reaches(west, east, {{ WaypointSpacing = 1 }}))
                assert(seen.Zed and not seen.Abc)
                local straight = reaches(west, east, {{ Costs = {{ Abc = math.huge }} }})
                assert(math.abs(crossing(straight, 0)) < 1)
                local round = reaches(west, east, {{ Costs = {{ Zed = math.huge }} }})
                assert(math.abs(crossing(round, 0)) > 5)
                "#
            ),
        );
    }
}

#[test]
fn an_area_holds_a_waypoint_on_its_low_face_and_not_its_high_one() {
    on(
        FLOOR,
        r#"
        modify(box(0, 3, 0, 10, 8, 30, { CanCollide = false }), { Label = "Door" })
        local seen = {}
        for _, point in reaches(west, east, { WaypointSpacing = 5 }) do
            if math.abs(math.abs(point.Position.X) - 5) < 0.001 then
                seen[math.sign(point.Position.X)] = point.Label
            end
        end
        assert(seen[-1] == "Door" and seen[1] == "Plastic", `{seen[-1]} {seen[1]}`)
        "#,
    );
}

#[test]
fn a_removed_modifier_lasts_until_its_tile_is_rebuilt() {
    on(
        r#"
        box(160, -0.5, 160, 60, 1, 24)
        local west, east = at(135, 0, 160), at(185, 0, 160)
        local wall = box(160, 9, 160, 2, 20, 24)
        local function doored()
            local door = modify(wall, { PassThrough = true, Label = "Door" })
            reaches(west, east)
            return door
        end
        "#,
        r#"
        doored():Destroy()
        assert(labels(reaches(west, east)).Door)
        wall.Color = Color3.new(1, 0, 0)
        box(224, -0.5, 175, 1, 1, 1)
        assert(labels(reaches(west, east)).Door)
        box(176, -0.5, 175, 1, 1, 1)
        fails(west, east)
        doored().PassThrough = false
        fails(west, east)
        "#,
    );
}
