use crate::runtime::scheduler::{Clock, Queue};
use crate::tests::*;
use rook_dom::Dom;

#[test]
fn dragger_methods_lifecycle_and_invalid_inputs() {
    expect(
        r#"
        local function attempt(label, fn)
            local ok, err = pcall(fn)
            print(label, ok and "ok" or tostring(err))
        end
        local part = Instance.new("Part")
        part.Size = Vector3.new(2, 2, 2)
        part.Anchored = true
        part.CFrame = CFrame.new(0, 10, 0)
        part.Parent = workspace
        local outside = Instance.new("Part")
        outside.Size = Vector3.new(2, 2, 2)
        local folder = Instance.new("Folder")
        folder.Parent = workspace
        local d = Instance.new("Dragger")
        print("class", d.ClassName, d:IsA("Instance"))
        local ray = Ray.new(Vector3.new(0, 100, 0), Vector3.new(0, -1, 0))
        attempt("move before down", function() d:MouseMove(ray) end)
        attempt("up before down", function() d:MouseUp() end)
        attempt("rotate before down", function() d:AxisRotate() end)
        attempt("down", function() d:MouseDown(part, Vector3.new(0, 0, 0), { part }) end)
        attempt("down twice", function() d:MouseDown(part, Vector3.new(0, 0, 0), { part }) end)
        attempt("rotate pending", function() d:AxisRotate() end)
        attempt("move bad ray", function() d:MouseMove(5) end)
        attempt("up", function() d:MouseUp() end)
        attempt("up twice", function() d:MouseUp() end)
        attempt("down missing mouse", function() d:MouseDown() end)
        attempt("down nil mouse", function() d:MouseDown(nil, Vector3.new(0, 0, 0), { part }) end)
        attempt("down folder mouse", function() d:MouseDown(folder, Vector3.new(0, 0, 0), { folder }) end)
        attempt("down outside workspace", function() d:MouseDown(outside, Vector3.new(0, 0, 0), { outside }) end)
        attempt("down empty parts", function() d:MouseDown(part, Vector3.new(0, 0, 0), {}) end)
        attempt("down mouse not in parts", function()
            local other = Instance.new("Part")
            other.Parent = workspace
            d:MouseDown(part, Vector3.new(0, 0, 0), { other })
        end)
        attempt("down unlisted folder", function() d:MouseDown(folder, Vector3.new(0, 0, 0), { part }) end)
        print("unmoved", part.Position == Vector3.new(0, 10, 0), part.Rotation == Vector3.zero)
        attempt("down part not base part", function() d:MouseDown(part, Vector3.new(0, 0, 0), { part, folder }) end)
        attempt("down bad point", function() d:MouseDown(part, 5, { part }) end)
        attempt("down bad parts", function() d:MouseDown(part, Vector3.new(0, 0, 0), 5) end)
        attempt("dot", function() return d.MouseDown(part, Vector3.new(0, 0, 0), { part }) end)
        attempt("wrong owner", function() return part:MouseDown(part, Vector3.new(0, 0, 0), { part }) end)
        "#,
        1,
        &[
            "class Dragger true",
            "move before down Call to LuaDragger::mouseMove without mouseDown",
            "up before down Call to LuaDragger::mouseUp without mouseDown",
            "rotate before down ok",
            "down ok",
            "down twice Call to LuaDragger::mouseDown when already dragging",
            "rotate pending ok",
            "move bad ray Unable to cast double to Ray",
            "up ok",
            "up twice Call to LuaDragger::mouseUp without mouseDown",
            "down missing mouse Argument 1 missing or nil",
            "down nil mouse Argument 1 missing or nil",
            "down folder mouse Only Part objects in the Workspace should be passed to a Dragger:MouseDown function",
            "down outside workspace Only Part objects in the Workspace should be passed to a Dragger:MouseDown function",
            "down empty parts Mouse part needs to be in the list of drag parts when you call Dragger::MouseDown",
            "down mouse not in parts Mouse part needs to be in the list of drag parts when you call Dragger::MouseDown",
            "down unlisted folder Mouse part needs to be in the list of drag parts when you call Dragger::MouseDown",
            "unmoved true true",
            "down part not base part Only Part objects in the Workspace should be passed to a Dragger:MouseDown function",
            "down bad point Unable to cast double to Vector3",
            "down bad parts Expected table argument, got number",
            "dot Expected ':' not '.' calling member function MouseDown",
            "wrong owner MouseDown is not a valid member of Part \"Workspace.Part\"",
        ],
    );
}

#[test]
fn dragger_moves_single_parts_by_the_grid_onto_surfaces() {
    expect(
        r#"
        local function near(a, b)
            return (a - b).Magnitude <= 1e-3
        end
        local floor = Instance.new("Part")
        floor.Size = Vector3.new(200, 2, 200)
        floor.Anchored = true
        floor.CFrame = CFrame.new(0, -1, 0)
        floor.Parent = workspace
        local d = Instance.new("Dragger")
        local part = Instance.new("Part")
        part.Size = Vector3.new(2, 2, 2)
        part.Anchored = true
        part.CFrame = CFrame.new(0, 10, 0)
        part.Parent = workspace
        d:MouseDown(part, Vector3.new(0, 0, 0), { part })
        d:MouseMove(Ray.new(Vector3.new(0, 100, 0), Vector3.new(0, -1, 0.001)))
        print("pending", near(part.CFrame.Position, Vector3.new(0, 10, 0)))
        d:MouseMove(Ray.new(Vector3.new(4, 100, 0), Vector3.new(0, -1, 0)))
        print("moved", near(part.CFrame.Position, Vector3.new(4, 1, 0)))
        d:MouseMove(Ray.new(Vector3.new(4.2, 100, 0), Vector3.new(0, -1, 0)))
        print("snapped", near(part.CFrame.Position, Vector3.new(4, 1, 0)))
        d:MouseUp()
        print("released", near(part.CFrame.Position, Vector3.new(4, 1, 0)))
        "#,
        1,
        &[
            "pending true",
            "moved true",
            "snapped true",
            "released true",
        ],
    );
}

#[test]
fn dragger_moves_groups_and_avoids_collisions() {
    expect(
        r#"
        local function near(a, b)
            return (a - b).Magnitude <= 1e-3
        end
        local wall = Instance.new("Part")
        wall.Size = Vector3.new(2, 20, 2)
        wall.Anchored = true
        wall.CFrame = CFrame.new(10, 10, 0)
        wall.Parent = workspace
        local d = Instance.new("Dragger")
        local a = Instance.new("Part")
        a.Size = Vector3.new(2, 2, 2)
        a.Anchored = true
        a.CFrame = CFrame.new(0, 10, 0)
        a.Parent = workspace
        local b = Instance.new("Part")
        b.Size = Vector3.new(2, 2, 2)
        b.Anchored = true
        b.CFrame = CFrame.new(0, 10, 4)
        b.Parent = workspace
        d:MouseDown(a, Vector3.new(0, 0, 0), { a, b })
        d:MouseMove(Ray.new(Vector3.new(9.5, 100, 0), Vector3.new(0, -1, 0)))
        print("group", near(a.CFrame.Position, Vector3.new(10, 21, 0)),
            near(b.CFrame.Position, Vector3.new(10, 21, 4)))
        print("kept apart", b.CFrame.Position.Z - a.CFrame.Position.Z == 4)
        d:MouseUp()
        "#,
        1,
        &["group true true", "kept apart true"],
    );
}

#[test]
fn a_dragged_part_is_not_lifted_over_a_part_in_a_world_model() {
    expect(
        r#"
        local function block(size, position, parent)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position = true, size, position
            part.Parent = parent or workspace
            return part
        end
        block(Vector3.new(20, 2, 20), Vector3.new(30, 0, 0))
        local model = Instance.new("WorldModel")
        model.Parent = workspace
        block(Vector3.new(1, 1, 1), Vector3.new(31.5, 1.5, 1.5), model)
        local part = block(Vector3.new(4, 2, 4), Vector3.new(0, 10, 0))
        local d = Instance.new("Dragger")
        d:MouseDown(part, Vector3.zero, { part })
        d:MouseMove(Ray.new(Vector3.new(30, 100, 0), Vector3.new(0, -100, 0)))
        print(part.Position.Y)
        d:MouseUp()
        "#,
        1,
        &["2"],
    );
}

#[test]
fn a_miss_keeps_the_last_placement_or_takes_a_falling_drag_to_the_origin() {
    expect(
        r#"
        local floor = Instance.new("Part")
        floor.Size = Vector3.new(60, 2, 60)
        floor.Anchored = true
        floor.CFrame = CFrame.new(0, -1, 0)
        floor.Parent = workspace
        local up = Ray.new(Vector3.new(0, 50, 0), Vector3.new(0, 100, 0))
        local level = Ray.new(Vector3.new(0, 50, 0), Vector3.new(100, 0, 0))
        local over = Ray.new(Vector3.new(8, 50, 0), Vector3.new(0, -100, 0))
        local past = Ray.new(Vector3.new(60, 50, 0), Vector3.new(0, -100, 0))
        for _, count in { 1, 2 } do
            for _, case in { { "rising first", { up } }, { "rising", { over, up } }, { "level", { over, level } }, { "falling", { over, past } } } do
                local parts = {}
                for i = 1, count do
                    parts[i] = Instance.new("Part")
                    parts[i].Size = Vector3.new(2, 2, 2)
                    parts[i].Anchored = true
                    parts[i].CFrame = CFrame.new(0, 10, i * 4)
                    parts[i].Parent = workspace
                end
                local d = Instance.new("Dragger")
                d:MouseDown(parts[1], Vector3.zero, parts)
                for _, ray in case[2] do
                    d:MouseMove(ray)
                end
                print(count, case[1], parts[1].Position.X, parts[1].Position.Y, parts[count].Position.Y)
                d:MouseUp()
                for _, part in parts do
                    part:Destroy()
                end
            end
        end
        "#,
        1,
        &[
            "1 rising first 0 10 10",
            "1 rising 8 1 1",
            "1 level 8 1 1",
            "1 falling 0 1 1",
            "2 rising first 0 10 10",
            "2 rising 8 1 1",
            "2 level 8 1 1",
            "2 falling 0 1 1",
        ],
    );
}

#[test]
fn a_drag_keeps_the_parts_its_first_falling_miss_found_under_it() {
    expect(
        r#"
        local function block(size, position)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position = true, size, position
            part.Parent = workspace
            return part
        end
        local under, aside = Vector3.new(0, 29, 0), Vector3.new(500, 29, 0)
        local start = Vector3.new(-100, 70, -110)
        block(Vector3.new(20, 2, 20), Vector3.new(200, 40, 200))
        local counted = block(Vector3.new(6, 2, 6), aside)
        local part = block(Vector3.new(2, 1, 4), start)
        local d = Instance.new("Dragger")
        local function drop(name)
            d:MouseMove(Ray.new(Vector3.new(-150, 300, -170), Vector3.new(0, -100, 0)))
            print(name, part.Position.Y)
        end
        d:MouseDown(part, Vector3.zero, { part })
        d:MouseMove(Ray.new(Vector3.new(200, 100, 200), Vector3.new(0, -100, 0)))
        counted.Position = under
        drop("there at the first miss")
        counted.Size = Vector3.new(6, 6, 6)
        drop("grown")
        block(Vector3.new(6, 2, 6), Vector3.new(0, 45, 0))
        drop("another arrives")
        counted.Parent = nil
        drop("gone")
        counted.Parent = workspace
        drop("back")
        d:MouseUp()
        part.Position = start
        d:MouseDown(part, Vector3.zero, { part })
        drop("next drag")
        counted:Destroy()
        drop("destroyed")
        d:MouseUp()
        "#,
        1,
        &[
            "there at the first miss 30.5",
            "grown 32.5",
            "another arrives 32.5",
            "gone 0.5",
            "back 0.5",
            "next drag 46.5",
            "destroyed 46.5",
        ],
    );
}

#[test]
fn a_group_snaps_across_x_and_z_from_the_hit_toward_where_it_was() {
    expect(
        r#"
        local function block(size, position)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position = true, size, position
            part.Parent = workspace
            return part
        end
        for _, case in {
            { Vector3.new(120, 60, 150), Vector3.new(-20, 25, 20), 1 },
            { Vector3.new(120, 60, 150), Vector3.new(30, 25, 20), 1 },
            { Vector3.new(120, 60, 150), Vector3.new(-20, 25, -20), 1.2 },
            { Vector3.new(-120, 60, -150), Vector3.new(9.49, 25, 2.49), 1 },
        } do
            local base = case[1]
            local wall = block(Vector3.new(2, 30, 30), base + Vector3.new(10.5, 0, 0))
            local a = block(Vector3.new(case[3], 1, case[3]), base + case[2])
            local b = block(Vector3.new(1, 3, 1), base + case[2] + Vector3.new(12, 0, 0))
            local d = Instance.new("Dragger")
            d:MouseDown(a, Vector3.new(0.2, 0, 0.3), { a, b })
            local from = Vector3.new(-10, 5, 0)
            workspace:Raycast(Vector3.new(0, 900, 0), Vector3.yAxis)
            for _ = 1, 2 do
                d:MouseMove(Ray.new(base + from, (Vector3.new(9.5, 1.3, 2.5) - from) * 2))
                print(string.format("%.2f %.2f", a.Position.X - base.X, a.Position.Z - base.Z))
            end
            d:MouseUp()
            wall:Destroy()
            a:Destroy()
            b:Destroy()
        end
        "#,
        1,
        &[
            "10.50 2.50",
            "9.50 3.50",
            "9.50 2.50",
            "10.50 3.50",
            "10.40 3.40",
            "10.40 3.40",
            "8.50 1.50",
            "9.50 2.50",
        ],
    );
}

#[test]
fn a_level_or_rising_ray_on_a_wall_does_not_move_a_group() {
    expect(
        r#"
        local function block(size, position)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position = true, size, position
            part.Parent = workspace
            return part
        end
        block(Vector3.new(2, 30, 30), Vector3.new(10.5, 60, 0))
        local a = block(Vector3.new(1, 1, 1), Vector3.new(-20, 85, 20))
        local b = block(Vector3.new(1, 3, 1), Vector3.new(-8, 85, 20))
        local d = Instance.new("Dragger")
        d:MouseDown(a, Vector3.zero, { a, b })
        local hit = Vector3.new(9.5, 61.3, 2.5)
        for _, case in {
            { "level square", Vector3.new(-10, 61.3, 2.5) },
            { "rising oblique", Vector3.new(-10, 57, 0) },
            { "falling", Vector3.new(-10, 65, 0) },
            { "level oblique", Vector3.new(-10, 61.3, -6) },
            { "rising square", Vector3.new(-10, 57, 2.5) },
        } do
            local before = a.Position
            d:MouseMove(Ray.new(case[2], (hit - case[2]) * 2))
            print(case[1], a.Position == before)
        end
        d:MouseUp()
        "#,
        1,
        &[
            "level square true",
            "rising oblique true",
            "falling false",
            "level oblique true",
            "rising square true",
        ],
    );
}

#[test]
fn a_single_part_dropped_at_the_origin_rests_on_what_is_under_it() {
    expect(
        r#"
        local function block(size, position, props)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position = true, size, position
            for key, value in props or {} do
                part[key] = value
            end
            part.Parent = workspace
            return part
        end
        local two, slab = Vector3.new(2, 1, 4), Vector3.new(6, 2, 6)
        local hidden = { CanCollide = false, CanQuery = false, Transparency = 1 }
        for _, case in {
            { "bare", two, nil, 30 },
            { "slab", two, Vector3.new(0, 29, 0), 30, hidden },
            { "footprint", two, Vector3.new(3.6, 29, 0), 30 },
            { "touching", two, Vector3.new(4, 29, 0), 30 },
            { "above the start", two, Vector3.new(0, 99, 0), 30 },
            { "across the start", two, Vector3.new(0, 70, 0), 30 },
            { "touching the start", two, Vector3.new(0, 71.5, 0), 30 },
            { "fraction", Vector3.new(1.3, 1, 2.7), nil, 30 },
            { "ray under the ground", two, nil, -10 },
        } do
            local under = case[3] and block(slab, case[3], case[5])
            local part = block(case[2], Vector3.new(-100, 70, -110))
            local d = Instance.new("Dragger")
            d:MouseDown(part, Vector3.new(0.6, 0, 0.3), { part })
            d:MouseMove(Ray.new(Vector3.new(-150, case[4], -170), Vector3.new(0, -100, 0)))
            local at = part.Position
            print(case[1], string.format("%.2f %.2f %.2f", at.X, at.Y, at.Z))
            d:MouseUp()
            part:Destroy()
            if under then
                under:Destroy()
            end
        end
        "#,
        1,
        &[
            "bare 0.00 0.50 0.00",
            "slab 0.00 30.50 0.00",
            "footprint 0.00 30.50 0.00",
            "touching 0.00 0.50 0.00",
            "above the start 0.00 0.50 0.00",
            "across the start 0.00 71.50 0.00",
            "touching the start 0.00 0.50 0.00",
            "fraction 0.35 0.50 -0.35",
            "ray under the ground -100.00 70.00 -110.00",
        ],
    );
}

#[test]
fn a_group_dropped_at_the_origin_rises_to_the_top_of_what_it_would_overlap() {
    expect(
        r#"
        local function block(size, position)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position = true, size, position
            part.Parent = workspace
            return part
        end
        block(Vector3.new(5, 0.2, 5), Vector3.new(8, 0.1, 4))
        local two = Vector3.new(2, 1, 4)
        local a = block(two, Vector3.new(-100, 120, -110))
        local b = block(two, Vector3.new(-94, 120, -110))
        local d = Instance.new("Dragger")
        d:MouseDown(a, Vector3.zero, { a, b })
        d:MouseMove(Ray.new(Vector3.new(-1500, 30, -1700), Vector3.new(0, -100, 0)))
        print(string.format("%.2f %.2f", a.Position.Y, b.Position.Y))
        d:AxisRotate(Enum.Axis.Z)
        print(string.format("%.2f %.2f %.2f", a.Position.X, a.Position.Y, b.Position.Y))
        d:MouseUp()
        "#,
        1,
        &["0.70 0.70", "3.00 3.70 -2.30"],
    );
}

#[test]
fn a_group_misses_a_floor_made_this_frame_until_a_query_sees_it() {
    expect(
        r#"
        local function block(size, position)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position = true, size, position
            part.Parent = workspace
            return part
        end
        local slab, two = Vector3.new(60, 2, 60), Vector3.new(2, 1, 4)
        block(slab, Vector3.new(150, 19, 150))
        local one = block(two, Vector3.new(160, 61, 170))
        local group = { block(two, Vector3.new(160, 61, 180)), block(two, Vector3.new(165, 61, 180)) }
        local down = Ray.new(Vector3.new(150, 90, 150), Vector3.new(0, -100, 0))
        for _, dragged in { group, { one } } do
            workspace:Raycast(Vector3.new(0, 900, 0), Vector3.yAxis)
            local top = block(slab, Vector3.new(150, 39, 150))
            local dragger = Instance.new("Dragger")
            dragger:MouseDown(dragged[1], Vector3.zero, dragged)
            dragger:MouseMove(down)
            local first = dragged[1].Position.Y
            workspace:Raycast(Vector3.new(0, 900, 0), Vector3.yAxis)
            dragger:MouseMove(down)
            print(first, dragged[1].Position.Y)
            dragger:MouseUp()
            top:Destroy()
            dragged[1].Position += Vector3.new(500, 0, 0)
        end
        "#,
        3,
        &["20.5 40.5", "40.5 40.5"],
    );
}

#[test]
fn dragger_axis_rotate_turns_parts_and_refuses_overlap() {
    expect(
        r#"
        local function near(a, b)
            return (a - b).Magnitude <= 1e-3
        end
        local floor = Instance.new("Part")
        floor.Size = Vector3.new(200, 2, 200)
        floor.Anchored = true
        floor.CFrame = CFrame.new(0, -1, 0)
        floor.Parent = workspace
        local d = Instance.new("Dragger")
        local part = Instance.new("Part")
        part.Size = Vector3.new(4, 1, 2)
        part.Anchored = true
        part.CFrame = CFrame.new(0, 10, 0)
        part.Parent = workspace
        d:MouseDown(part, Vector3.new(0, 0, 0), { part })
        d:MouseMove(Ray.new(Vector3.new(1, 100, 0), Vector3.new(0, -1, 0)))
        local x, y, z = part.CFrame:ToOrientation()
        print("placed", near(part.CFrame.Position, Vector3.new(1, 0.5, 0)),
            math.abs(x) < 1e-3 and math.abs(y) < 1e-3 and math.abs(z) < 1e-3)
        d:AxisRotate(Enum.Axis.X)
        x, y, z = part.CFrame:ToOrientation()
        print("rotated x", math.abs(x + math.pi / 2) < 1e-3, math.abs(y) < 1e-3, math.abs(z) < 1e-3)
        d:AxisRotate()
        x, y, z = part.CFrame:ToOrientation()
        print("rotated again", math.abs(math.abs(x) - math.pi) < 1e-3 or math.abs(x) < 1e-3)
        local wall = Instance.new("Part")
        wall.Size = Vector3.new(2, 20, 2)
        wall.Anchored = true
        wall.CFrame = CFrame.new(0, 5, 2.5)
        wall.Parent = workspace
        local before = part.CFrame
        d:AxisRotate(Enum.Axis.Z)
        print("blocked", near(part.CFrame.Position, before.Position),
            part.CFrame.RightVector:Dot(before.RightVector) > 0.999)
        d:MouseUp()
        "#,
        1,
        &[
            "placed true true",
            "rotated x true true true",
            "rotated again true",
            "blocked true true",
        ],
    );
}

#[test]
fn dragger_restores_joints_on_release() {
    expect(
        r#"
        local floor = Instance.new("Part")
        floor.Size = Vector3.new(200, 2, 200)
        floor.Anchored = true
        floor.CFrame = CFrame.new(0, -1, 0)
        floor.Parent = workspace
        local d = Instance.new("Dragger")
        local a = Instance.new("Part")
        a.Size = Vector3.new(2, 2, 2)
        a.Anchored = true
        a.CFrame = CFrame.new(0, 10, 0)
        a.Parent = workspace
        local b = Instance.new("Part")
        b.Size = Vector3.new(2, 2, 2)
        b.Anchored = true
        b.CFrame = CFrame.new(5, 10, 0)
        b.Parent = workspace
        local weld = Instance.new("WeldConstraint")
        weld.Part0 = a
        weld.Part1 = b
        weld.Parent = workspace
        d:MouseDown(a, Vector3.new(0, 0, 0), { a })
        d:MouseMove(Ray.new(Vector3.new(4, 100, 0), Vector3.new(0, -1, 0)))
        print("held", weld.Enabled)
        d:MouseUp()
        print("released", weld.Enabled)
        d:MouseDown(a, Vector3.new(0, 0, 0), { a })
        d:MouseMove(Ray.new(Vector3.new(6, 100, 0), Vector3.new(0, -1, 0)))
        print("held again", weld.Enabled)
        d:MouseUp()
        print("released again", weld.Enabled)
        "#,
        1,
        &[
            "held false",
            "released true",
            "held again false",
            "released again true",
        ],
    );
}

const DRAG: &str = r#"
    local V = Vector3.new
    local function block(size, position)
        local part = Instance.new("Part")
        part.Anchored = true
        part.Size = size
        part.CFrame = CFrame.new(position)
        part.Parent = workspace
        return part
    end
    block(V(80, 2, 80), V(0, 999, 0))
    local part = block(V(2, 2, 2), V(0, 1001, 0))
    local dragger = Instance.new("Dragger")
    local function pose(object)
        local x, y, z = (object or part).CFrame:ToOrientation()
        local p, r = (object or part).Position, V(x, y, z) * 180 / math.pi
        local function show(v, places)
            local scale = 10 ^ places
            local out = {}
            for i, n in { v.X, v.Y, v.Z } do
                out[i] = tostring(math.round(n * scale) / scale + 0)
            end
            return table.concat(out, ",")
        end
        return show(p, 2) .. " " .. show(r, 0)
    end
    local function down(x, z)
        return Ray.new(V(x, 1030, z), V(0, -100, 0))
    end
    local function move(label, ray)
        dragger:MouseMove(ray)
        print(label, pose())
    end
"#;

#[test]
fn dragged_parts_follow_the_ray_at_the_height_they_rest() {
    let source = format!(
        "{DRAG}{}",
        r#"
        dragger:MouseDown(part, V(0, 0, 0), { part })
        move("threshold", Ray.new(V(0.2, 1030, 0), V(0, -100, 0)))
        move("fraction", down(12.3, 6.7))
        move("unit direction", Ray.new(V(5, 1030, 5), V(0, -1, 0)))
        move("slanted", Ray.new(V(-20, 1020, 0), V(100, -100, 0)))
        block(V(4, 6, 4), V(20, 1003, 0))
        move("onto wall", down(20, 0))
        move("beside wall", down(17.5, 0))
        move("off floor", down(60, 0))
        dragger:MouseUp()
        print("after up", select(2, pcall(function() dragger:MouseMove(down(0, 0)) end)))
        "#
    );
    expect(
        &source,
        1,
        &[
            "threshold 0,1001,0 0,0,0",
            "fraction 12,1001,7 0,0,0",
            "unit direction 5,1001,5 0,0,0",
            "slanted -1,1001,0 0,0,0",
            "onto wall 20,1007,0 0,0,0",
            "beside wall 18,1007,0 0,0,0",
            "off floor 0,1001,0 0,0,0",
            "after up Call to LuaDragger::mouseMove after mouseUp",
        ],
    );
}

#[test]
fn single_parts_turn_in_the_surface_frame_and_groups_about_their_center() {
    let source = format!(
        "{DRAG}{}",
        r#"
        local function turn(label, axis)
            dragger:AxisRotate(axis)
            print(label, pose())
        end
        dragger:MouseDown(part, V(0, 0, 0), { part })
        move("moved", down(-1, 0))
        turn("default")
        turn("y", Enum.Axis.Y)
        turn("z", Enum.Axis.Z)
        move("turned", down(8, -8))
        dragger:MouseUp()
        part.CFrame = CFrame.new(0, 1001, 0)
        block(V(4, 6, 4), V(20, 1003, 0))
        local second = block(V(2, 2, 2), V(4, 1001, 0))
        dragger:MouseDown(part, V(0, 0, 0), { part, second })
        move("group", down(-10, 10))
        print("second", pose(second))
        turn("group turn", Enum.Axis.Y)
        print("second", pose(second))
        move("group wall", down(20, 0))
        print("second", pose(second))
        dragger:MouseUp()
        part.CFrame = CFrame.new(-20, 1001, -20)
        second.CFrame = CFrame.new(-16, 1001, -20)
        dragger:MouseDown(part, V(0, 0, 0), { part, second })
        move("group again", down(-10, 10))
        turn("group z", Enum.Axis.Z)
        print("second", pose(second))
        "#
    );
    expect(
        &source,
        1,
        &[
            "moved -1,1001,0 0,0,0",
            "default -1,1001,0 -90,0,0",
            "y -1,1001,0 0,-90,90",
            "z -1,1001,0 0,0,90",
            "turned 8,1001,-8 0,0,90",
            "group -10,1001,10 0,0,0",
            "second -6,1001,10 0,0,0",
            "group turn -8,1001,12 0,90,0",
            "second -8,1001,8 0,90,0",
            "group wall 20,1007,0 0,90,0",
            "second 20,1007,-4 0,90,0",
            "group again -10,1001,10 0,0,0",
            "group z -8,1003,10 0,0,-90",
            "second -8,999,10 0,0,-90",
        ],
    );
}

#[test]
fn dragger_rests_turns_and_snaps_in_the_frame_of_the_face_hit() {
    let source = format!(
        "{DRAG}{}",
        r#"
        local base = CFrame.new(600, 300, 600)
        local function run(label, size, offset, turn, target, from)
            local surface = block(size, V(0, 0, 0))
            surface.CFrame = base * CFrame.new(offset) * turn
            local part = block(V(2, 1, 4), V(0, 0, 0))
            part.CFrame = base * CFrame.new(-15, 10, 20)
            local function show()
                local function round(v)
                    local out = {}
                    for i, n in { v.X, v.Y, v.Z } do
                        out[i] = tostring(math.round(n * 1000) / 1000 + 0)
                    end
                    return table.concat(out, ",")
                end
                print(label, round(part.Position - base.Position),
                    round(part.CFrame.RightVector), round(part.CFrame.UpVector))
            end
            local function aim(at)
                return Ray.new(base.Position + from, at - from)
            end
            dragger:MouseDown(part, V(0.25, 0, 0.5), { part })
            dragger:MouseMove(aim(target))
            show()
            for _, axis in { Enum.Axis.X, Enum.Axis.Y, Enum.Axis.Z } do
                dragger:AxisRotate(axis)
                show()
            end
            dragger:MouseMove(aim(target + V(0, 0.7, 0.7)))
            show()
            dragger:MouseUp()
            part:Destroy()
            surface:Destroy()
        end
        run("wall", V(1, 30, 30), V(10, 0, 0), CFrame.identity, V(9.5, 1.3, 2.2), V(-10, 5, 0))
        run("ceiling", V(30, 1, 30), V(0, 10, 0), CFrame.identity, V(1.3, 9.5, 2.2), V(0, -5, 0))
        run("slope", V(30, 1, 30), V(0, 0, 0), CFrame.Angles(0, 0, math.rad(30)), V(0, 0.6, 1.2), V(0, 12, 0))
        "#
    );
    expect(
        &source,
        1,
        &[
            "wall 8.5,1.5,2 1,0,0 0,1,0",
            "wall 8.5,1.5,2 0,1,0 -1,0,0",
            "wall 8.5,1.5,2 0,1,0 0,0,1",
            "wall 8.5,1.5,2 0,0,-1 0,1,0",
            "wall 7.5,2.5,3 0,0,-1 0,1,0",
            "ceiling -15,10,20 1,0,0 0,1,0",
            "ceiling -15,10,20 1,0,0 0,1,0",
            "ceiling -15,10,20 1,0,0 0,1,0",
            "ceiling -15,10,20 1,0,0 0,1,0",
            "ceiling -15,10,20 1,0,0 0,1,0",
            "slope -0.5,0.866,1 0.866,0.5,0 -0.5,0.866,0",
            "slope -0.5,0.866,1 0.866,0.5,0 0,0,-1",
            "slope -0.5,0.866,1 -0.5,0.866,0 0,0,-1",
            "slope -0.5,0.866,1 -0.5,0.866,0 -0.866,-0.5,0",
            "slope 0.549,2.049,1 -0.5,0.866,0 -0.866,-0.5,0",
        ],
    );
}

fn drag_beside_terrain(source: &str) -> Vec<String> {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let terrain = dom.create_by_name("Terrain").unwrap();
    dom.set_parent(terrain, Some(workspace)).unwrap();
    let rt = crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    for _ in 0..4 {
        let dt = rt.world_mut().scheduler.begin_frame();
        rt.resume_due(Queue::Legacy);
        rt.step_heartbeat(dt);
    }
    rt.take_log().into_iter().map(|e| e.message).collect()
}

#[test]
fn an_empty_terrain_does_not_stop_a_drag() {
    assert_eq!(
        drag_beside_terrain(
            r#"
            local floor = Instance.new("Part")
            floor.Size = Vector3.new(40, 2, 40)
            floor.Anchored = true
            floor.CFrame = CFrame.new(0, 19, 0)
            floor.Parent = workspace
            local part = Instance.new("Part")
            part.Size = Vector3.new(2, 2, 2)
            part.Anchored = true
            part.CFrame = CFrame.new(-10, 40, -10)
            part.Parent = workspace
            local d = Instance.new("Dragger")
            d:MouseDown(part, Vector3.zero, { part })
            d:MouseMove(Ray.new(Vector3.new(0, 100, 0), Vector3.new(0, -200, 0)))
            print(part.Position)
            "#
        ),
        ["0, 21, 0"]
    );
}

#[test]
fn a_group_comes_to_rest_on_top_of_a_wall_under_the_ray() {
    expect(
        r#"
        local function block(size, position)
            local part = Instance.new("Part")
            part.Anchored = true
            part.Size = size
            part.Position = position
            part.Parent = workspace
            return part
        end
        block(Vector3.new(34, 10, 1), Vector3.new(-23, 5, -6))
        block(Vector3.new(12, 10, 1), Vector3.new(0, 5, -6))
        for _, height in { 0, 5 } do
            local floor = block(Vector3.new(60, 2, 60), Vector3.new(0, height - 1, 0))
            local a = block(Vector3.new(2, 2, 2), Vector3.new(8, height + 1, 8))
            local b = block(Vector3.new(2, 2, 2), Vector3.new(12, height + 1, 8))
            local d = Instance.new("Dragger")
            d:MouseDown(a, Vector3.zero, { a, b })
            workspace:Raycast(Vector3.new(0, 900, 0), Vector3.yAxis)
            for _, at in { Vector3.new(-10, 40, -10), Vector3.new(-12, 40, -6) } do
                d:MouseMove(Ray.new(at + Vector3.new(0, height, 0), Vector3.new(0, -100, 0)))
                print(a.Position.X, a.Position.Y, a.Position.Z, b.Position.X, b.Position.Y)
            end
            d:MouseUp()
            floor:Destroy()
            a:Destroy()
            b:Destroy()
        end
        "#,
        1,
        &[
            "-10 1 -10 -6 1",
            "-12 11 -6 -8 11",
            "-10 6 -10 -6 6",
            "-12 11 -6 -8 11",
        ],
    );
}

#[test]
fn a_falling_miss_below_the_ground_keeps_the_last_placement() {
    expect(
        r#"
        local wall = Instance.new("Part")
        wall.Anchored, wall.Size, wall.Position = true, Vector3.new(2, 30, 30), Vector3.new(10, 60, 0)
        wall.Parent = workspace
        local part = Instance.new("Part")
        part.Anchored, part.Size, part.Position = true, Vector3.new(2, 1, 4), Vector3.new(-100, 70, -110)
        part.Parent = workspace
        local d = Instance.new("Dragger")
        d:MouseDown(part, Vector3.zero, { part })
        d:MouseMove(Ray.new(Vector3.new(-10, 60, 0), Vector3.new(40, 0, 0) + Vector3.new(0, -1, 0)))
        local placed = part.Position
        for _, height in { -0.001, -5, 0 } do
            d:MouseMove(Ray.new(Vector3.new(-150, height, -170), Vector3.new(0, -100, 0)))
            print(height, part.Position == placed, part.Position.X)
        end
        "#,
        1,
        &["-0.001 true 8", "-5 true 8", "0 false 0"],
    );
}

#[test]
fn a_falling_miss_takes_a_single_part_to_the_origin_only_from_above_the_last_hit() {
    expect(
        r#"
        local function block(size, frame)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.CFrame = true, size, frame
            part.Parent = workspace
            return part
        end
        local function onto(x, z)
            return Ray.new(Vector3.new(x, 200, z), Vector3.new(0, -300, 0))
        end
        local function miss(height, x)
            return Ray.new(Vector3.new(x or -1500, height, -1700), Vector3.new(0, -100, 0))
        end
        local floor = CFrame.new(200, 40, 200)
        local slope = floor * CFrame.Angles(0, 0, math.rad(30))
        local onWall = Ray.new(Vector3.new(-10, 65, 0), Vector3.new(39, -7.4, 0))
        local onCeiling = Ray.new(Vector3.new(300, 60, 200), Vector3.new(0, 100, 0))
        local function run(name, count, surface, steps)
            local surfaces = {
                floor = block(Vector3.new(20, 2, 20), floor),
                slope = surface == slope and block(Vector3.new(20, 2, 20), slope),
                wall = block(Vector3.new(2, 30, 30), CFrame.new(10.5, 60, 0)),
                ceiling = block(Vector3.new(20, 2, 20), CFrame.new(300, 81, 200)),
            }
            if surface == slope then
                surfaces.floor:Destroy()
            end
            local parts = {}
            for i = 1, count do
                parts[i] = block(Vector3.new(2, 1, 4), CFrame.new(-100 + i * 6, 120, -110))
            end
            local d = Instance.new("Dragger")
            d:MouseDown(parts[1], Vector3.zero, parts)
            workspace:Raycast(Vector3.new(0, 900, 0), Vector3.yAxis)
            local moved = {}
            for _, step in steps do
                local before = parts[1].Position
                if step == "away" then
                    parts[1].Position = Vector3.new(-50, 50, -50)
                else
                    d:MouseMove(step)
                    table.insert(moved, parts[1].Position == before and "stays" or "moves")
                end
            end
            print(name, table.concat(moved, " "))
            d:Destroy()
            for _, part in parts do
                part:Destroy()
            end
            for _, object in surfaces do
                if object then
                    object:Destroy()
                end
            end
        end
        run("under the floor", 1, floor, { onto(200, 200), miss(40.99), miss(30), miss(41) })
        run("a new hit", 1, floor, { miss(30), onto(200, 200), miss(30) })
        run("after reaching the origin", 1, floor, { onto(200, 200), miss(300), "away", miss(30) })
        run("behind a slope", 1, slope, { onto(200, 200), miss(300, 1500), miss(10) })
        run("a wall", 1, floor, { onWall, miss(30, 1500) })
        run("a ceiling", 1, floor, { onto(200, 200), onCeiling, miss(60) })
        run("a group", 2, floor, { onto(200, 200), miss(30) })
        "#,
        1,
        &[
            "under the floor moves stays stays moves",
            "a new hit moves moves stays",
            "after reaching the origin moves moves moves",
            "behind a slope moves stays moves",
            "a wall moves moves",
            "a ceiling moves moves stays",
            "a group moves moves",
        ],
    );
}

#[test]
fn a_single_part_does_not_turn_after_a_falling_miss_took_it_to_the_origin() {
    expect(
        r#"
        local floor = Instance.new("Part")
        floor.Anchored, floor.Size, floor.Position = true, Vector3.new(20, 2, 20), Vector3.new(200, 40, 200)
        floor.Parent = workspace
        local onto = Ray.new(Vector3.new(200, 200, 200), Vector3.new(0, -300, 0))
        local past = Ray.new(Vector3.new(-150, 300, -170), Vector3.new(0, -100, 0))
        local below = Ray.new(Vector3.new(-150, -5, -170), Vector3.new(0, -100, 0))
        local up = Ray.new(Vector3.new(-150, 300, -170), Vector3.new(0, 100, 0))
        for _, case in {
            { "after a hit", 1, { onto } },
            { "after a miss", 1, { onto, past } },
            { "miss then kept rays", 1, { past, up, below } },
            { "miss then hit", 1, { past, onto } },
            { "group after a miss", 2, { past } },
        } do
            local parts = {}
            for i = 1, case[2] do
                parts[i] = Instance.new("Part")
                parts[i].Anchored, parts[i].Size = true, Vector3.new(2, 1, 4)
                parts[i].Position = Vector3.new(-100 + i * 6, 120, -110)
                parts[i].Parent = workspace
            end
            local d = Instance.new("Dragger")
            d:MouseDown(parts[1], Vector3.zero, parts)
            for _, ray in case[3] do
                d:MouseMove(ray)
            end
            local before = parts[1].CFrame
            d:AxisRotate(Enum.Axis.Z)
            print(case[1], parts[1].CFrame ~= before)
            d:Destroy()
            for _, part in parts do
                part:Destroy()
            end
        end
        "#,
        1,
        &[
            "after a hit true",
            "after a miss false",
            "miss then kept rays false",
            "miss then hit true",
            "group after a miss true",
        ],
    );
}

#[test]
fn a_surface_facing_down_takes_one_part_only_after_the_drag_has_moved_it() {
    expect(
        r#"
        local function block(size, position)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position = true, size, position
            part.Parent = workspace
            return part
        end
        block(Vector3.new(20, 2, 20), Vector3.new(200, 40, 200))
        block(Vector3.new(20, 2, 20), Vector3.new(300, 81, 200))
        local onto = Ray.new(Vector3.new(200, 200, 200), Vector3.new(0, -300, 0))
        local past = Ray.new(Vector3.new(-150, 300, -170), Vector3.new(0, -100, 0))
        local under = Ray.new(Vector3.new(300, 60, 200), Vector3.new(0, 100, 0))
        for _, case in {
            { "first", 1, {} },
            { "after a hit", 1, { onto } },
            { "after a miss", 1, { past } },
            { "group after a hit", 2, { onto } },
        } do
            local parts = {}
            for i = 1, case[2] do
                parts[i] = block(Vector3.new(2, 1, 4), Vector3.new(-106 + i * 6, 120, -110))
            end
            local d = Instance.new("Dragger")
            d:MouseDown(parts[1], Vector3.zero, parts)
            for _, ray in case[3] do
                d:MouseMove(ray)
            end
            d:MouseMove(under)
            local at = parts[1].Position
            d:AxisRotate(Enum.Axis.Z)
            local right = parts[1].CFrame.RightVector
            print(case[1], at.X, at.Y, at.Z, math.round(right.X) + 0, math.round(right.Z) + 0)
            d:Destroy()
            for _, part in parts do
                part:Destroy()
            end
        end
        "#,
        1,
        &[
            "first -100 120 -110 1 0",
            "after a hit 300 79.5 200 0 1",
            "after a miss 300 79.5 200 0 1",
            "group after a hit -100 120 -110 0 0",
        ],
    );
}

#[test]
fn a_blocked_part_rests_on_its_latest_support_while_that_is_still_under_it_or_stays() {
    expect(
        r#"
        local function block(size, position)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position = true, size, position
            part.Parent = workspace
            return part
        end
        local function down(x)
            return Ray.new(Vector3.new(x, 200, 200), Vector3.new(0, -300, 0))
        end
        for _, case in {
            { "no support yet", {} },
            { "open floor", { 190 } },
            { "the wall", { 201.7 } },
            { "a roof", { 200.2 } },
            { "a lowered roof", { 200.2, Vector3.new(200, 49, 200) } },
            { "a removed roof", { 200.2, "gone" } },
            { "a roof then a ledge", { 200.2, 204.2 } },
        } do
            local made = {
                block(Vector3.new(40, 2, 40), Vector3.new(200, 40, 200)),
                block(Vector3.new(4, 6, 4), Vector3.new(200, 44, 200)),
            }
            local roof
            if case[1]:find("roof") then
                roof = block(Vector3.new(4, 1, 4), Vector3.new(200, 50, 200))
                table.insert(made, roof)
            end
            if case[1]:find("ledge") then
                table.insert(made, block(Vector3.new(4, 1, 4), Vector3.new(204, 46.5, 200)))
            end
            local part = block(Vector3.new(2, 2, 2), Vector3.new(188, 42, 188))
            table.insert(made, part)
            local d = Instance.new("Dragger")
            d:MouseDown(part, Vector3.zero, { part })
            for _, step in case[2] do
                if type(step) == "number" then
                    d:MouseMove(down(step))
                elseif step == "gone" then
                    roof.Parent = nil
                else
                    roof.Position = step
                end
            end
            d:MouseMove(down(197.6))
            d:MouseMove(down(197.7))
            print(case[1], part.Position.X, part.Position.Y, part.Position.Z)
            d:Destroy()
            for _, object in made do
                object:Destroy()
            end
        end
        "#,
        1,
        &[
            "no support yet 188 42 188",
            "open floor 190 42 200",
            "the wall 198 48 200",
            "a roof 198 51.5 200",
            "a lowered roof 198 50.5 200",
            "a removed roof 200 51.5 200",
            "a roof then a ledge 204 48 200",
        ],
    );
}

#[test]
fn a_part_that_cannot_collide_still_blocks_a_dragged_part_and_lifts_a_group() {
    expect(
        r#"
        local function block(size, position)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position = true, size, position
            part.Parent = workspace
            return part
        end
        block(Vector3.new(60, 2, 60), Vector3.new(200, 40, 200))
        for _, query in { true, false } do
            for _, count in { 1, 2 } do
                local wall = block(Vector3.new(4, 6, 4), Vector3.new(200, 44, 200))
                wall.CanCollide, wall.CanQuery = false, query
                local parts = {}
                for i = 1, count do
                    parts[i] = block(Vector3.new(2, 2, 2), Vector3.new(188, 42, 182 + i * 6))
                end
                local d = Instance.new("Dragger")
                d:MouseDown(parts[1], Vector3.zero, parts)
                d:MouseMove(Ray.new(Vector3.new(197.6, 200, 200), Vector3.new(0, -300, 0)))
                local at = parts[1].Position
                print(query, count, at.X, at.Y, at.Z)
                d:Destroy()
                wall:Destroy()
                for _, part in parts do
                    part:Destroy()
                end
            end
        end
        "#,
        1,
        &[
            "true 1 188 42 188",
            "true 2 198 48 200",
            "false 1 188 42 188",
            "false 2 198 48 200",
        ],
    );
}

#[test]
fn a_refused_move_forgets_the_support_until_the_part_is_placed_again() {
    expect(
        r#"
        local function block(size, position)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.Position = true, size, position
            part.Parent = workspace
            return part
        end
        local function down(x)
            return Ray.new(Vector3.new(x, 200, 200), Vector3.new(0, -300, 0))
        end
        block(Vector3.new(60, 2, 60), Vector3.new(200, 40, 200))
        block(Vector3.new(4, 6, 4), Vector3.new(200, 44, 200))
        block(Vector3.new(8, 1, 4), Vector3.new(202, 50, 200))
        block(Vector3.new(1, 4, 1), Vector3.new(205, 53, 200))
        block(Vector3.new(1, 4, 1), Vector3.new(181, 43, 200))
        for _, case in {
            { "no refusal", {} },
            { "refused on the support", { 204.2 } },
            { "refused elsewhere", { 180.2 } },
            { "placed again", { 180.2, 201.2 } },
        } do
            local part = block(Vector3.new(2, 1, 4), Vector3.new(188, 41.5, 188))
            local d = Instance.new("Dragger")
            d:MouseDown(part, Vector3.zero, { part })
            d:MouseMove(down(200.2))
            for _, x in case[2] do
                d:MouseMove(down(x))
            end
            d:MouseMove(down(197.6))
            local at = part.Position
            local before = part.CFrame
            d:AxisRotate(Enum.Axis.X)
            print(case[1], at.X, at.Y, part.CFrame ~= before)
            d:Destroy()
            part:Destroy()
        end
        "#,
        1,
        &[
            "no refusal 198 51 true",
            "refused on the support 200 51 true",
            "refused elsewhere 200 51 true",
            "placed again 198 51 true",
        ],
    );
}

#[test]
fn a_group_on_a_slope_snaps_across_x_and_z_and_every_part_clears_the_surface() {
    expect(
        r#"
        local function block(size, frame)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.CFrame = true, size, frame
            part.Parent = workspace
            return part
        end
        for _, case in {
            { 0, 6, 0, Vector3.new(10.3, 180, 130) },
            { 0, 6, 0, Vector3.new(10.7, 180, 130.4) },
            { 37, 0, 6, Vector3.new(10.3, 180, 130.7) },
            { 0, 6, 0, Vector3.new(10.3, 180, 130), true },
        } do
            local turn, target = math.rad(case[1]), case[4]
            local lean = math.rad(45)
            local n = Vector3.new(-math.sin(lean) * math.cos(turn), math.cos(lean), -math.sin(lean) * math.sin(turn))
            local uphill = Vector3.new(math.cos(lean) * math.cos(turn), math.sin(lean), math.cos(lean) * math.sin(turn))
            local forward = Vector3.new(math.cos(turn), 0, math.sin(turn))
            local across = Vector3.new(-math.sin(turn), 0, math.cos(turn))
            local surface = block(Vector3.new(2, 40, 30), CFrame.fromMatrix(target - n, n, uphill))
            local start = target + Vector3.new(-30, 25, -15)
            local a = block(Vector3.new(2, 2, 2), CFrame.new(start))
            local offset = case[5] and forward * case[2] or across * (case[2] + case[3])
            local b = block(Vector3.new(2, 2, 2), CFrame.new(start + offset))
            local d = Instance.new("Dragger")
            d:MouseDown(a, Vector3.zero, { a, b })
            local from = target - forward * 20 + Vector3.new(0, 10, 0)
            workspace:Raycast(Vector3.new(0, 900, 0), Vector3.yAxis)
            d:MouseMove(Ray.new(from, (target - from) * 2))
            local at, other = a.Position, b.Position
            print(string.format("%.3f %.3f %.3f %.3f %.3f %.3f", at.X, at.Y, at.Z, other.X, other.Y, other.Z))
            d:Destroy()
            surface:Destroy()
            a:Destroy()
            b:Destroy()
        end
        "#,
        1,
        &[
            "10.000 181.700 130.000 10.000 181.700 136.000",
            "11.000 182.300 130.000 11.000 182.300 136.000",
            "10.000 182.341 131.000 6.389 182.341 135.792",
            "10.000 187.700 130.000 16.000 187.700 130.000",
        ],
    );
}

#[test]
fn a_falling_miss_moves_one_placed_part_toward_the_origin_by_whole_grid_steps() {
    expect(
        r#"
        local function block(size, frame)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.CFrame = true, size, frame
            part.Parent = workspace
            return part
        end
        local function onto(x)
            return Ray.new(Vector3.new(x, 200, 200), Vector3.new(0, -300, 0))
        end
        local past = Ray.new(Vector3.new(-1500, 300, -1700), Vector3.new(0, -100, 0))
        local onWall = Ray.new(Vector3.new(-10, 65, 0), Vector3.new(39, -7.4, 0))
        local pastOther = Ray.new(Vector3.new(-900, 400, 1700), Vector3.new(0, -100, 0))
        local flat = Vector3.new(2, 1, 4)
        local ground = CFrame.new(200.25, 40, 200)
        for _, case in {
            { flat, ground * CFrame.Angles(0, 0, math.rad(30)), { onto(203.6), past, past } },
            { flat, CFrame.new(400, 40, 200.25) * CFrame.Angles(math.rad(30), 0, 0), { onto(400), pastOther } },
            { flat, ground * CFrame.Angles(0, 0, math.rad(30)), { onto(200), "turn", past } },
            { Vector3.new(3, 1, 3), CFrame.new(200, 40, 200), { onto(200), past, past } },
            { flat, CFrame.new(10.75, 60, 0), { onWall, past } },
        } do
            local surface = block(case[2].Position.X < 100 and Vector3.new(2, 30, 30) or Vector3.new(20, 2, 20), case[2])
            local part = block(case[1], CFrame.new(-100, 120, -110))
            local d = Instance.new("Dragger")
            d:MouseDown(part, Vector3.zero, { part })
            for _, step in case[3] do
                if step == "turn" then
                    d:AxisRotate(Enum.Axis.Y)
                else
                    d:MouseMove(step)
                end
            end
            local at, up = part.Position, part.CFrame.UpVector
            print(string.format("%.3f %.3f %.3f %.3f %.3f %.3f", at.X, at.Y, at.Z, up.X, up.Y, up.Z))
            d:Destroy()
            surface:Destroy()
            part:Destroy()
        end
        "#,
        1,
        &[
            "-0.170 0.933 0.000 -0.500 0.866 0.000",
            "0.000 1.433 0.134 0.000 0.866 0.500",
            "0.366 1.116 0.000 -0.866 -0.500 0.000",
            "-0.500 0.500 -0.500 0.000 1.000 0.000",
            "-0.250 0.500 0.000 0.000 1.000 0.000",
        ],
    );
}

#[test]
fn a_part_between_two_faces_lies_on_the_first_in_right_top_back_left_bottom_front_order() {
    expect(
        r#"
        local function block(size, frame)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.CFrame = true, size, frame
            part.Parent = workspace
            return part
        end
        local function resting(frame, normal)
            for _, axis in { { "X", frame.RightVector }, { "Y", frame.UpVector }, { "Z", -frame.LookVector } } do
                local along = axis[2]:Dot(normal)
                if math.abs(along) > 0.99 then
                    return (along < 0 and "+" or "-") .. axis[1]
                end
            end
        end
        local function turned(x, y, z)
            return CFrame.Angles(math.rad(x), math.rad(y), math.rad(z))
        end
        for _, case in {
            { "z", 45, turned(0, 0, 0) },
            { "z", -45, turned(0, 0, 0) },
            { "x", 45, turned(0, 0, 0) },
            { "x", -45, turned(0, 0, 0) },
            { "z", 45, turned(180, 0, 0) },
            { "z", 45, turned(180, 180, 0) },
            { "wall", 45, turned(0, 180, 0) },
            { "z", 44.999, turned(0, 0, 0) },
            { "z", 45.001, turned(0, 270, 0) },
        } do
            local kind, tilt = case[1], math.rad(case[2])
            local surface, ray
            if kind == "wall" then
                surface = block(Vector3.new(2, 30, 30), CFrame.new(200, 60, 200) * CFrame.Angles(0, tilt, 0))
                local out = -surface.CFrame.RightVector
                local at = surface.Position + out
                local from = at + out * 20 + Vector3.new(0, 0.5, 0)
                ray = Ray.new(from, (at - from) * 2)
            else
                local turn = kind == "z" and CFrame.Angles(0, 0, tilt) or CFrame.Angles(tilt, 0, 0)
                surface = block(Vector3.new(20, 2, 20), CFrame.new(200, 40, 200) * turn)
                ray = Ray.new(Vector3.new(200, 200, 200), Vector3.new(0, -300, 0))
            end
            local part = block(Vector3.new(2, 6, 4), CFrame.new(-100, 120, -110) * case[3])
            local params = RaycastParams.new()
            params.FilterType = Enum.RaycastFilterType.Exclude
            params.FilterDescendantsInstances = { part }
            local normal = workspace:Raycast(ray.Origin, ray.Direction, params).Normal
            local d = Instance.new("Dragger")
            d:MouseDown(part, Vector3.zero, { part })
            d:MouseMove(ray)
            print(resting(part.CFrame, normal))
            d:Destroy()
            surface:Destroy()
            part:Destroy()
        end
        "#,
        1,
        &["+X", "-X", "-Y", "+Z", "+X", "+Y", "+Z", "-Y", "-Z"],
    );
}

#[test]
fn a_single_part_halfway_between_grid_lines_takes_the_lower_one_in_the_surface_frame() {
    expect(
        r#"
        local function block(size, frame)
            local part = Instance.new("Part")
            part.Anchored, part.Size, part.CFrame = true, size, frame
            part.Parent = workspace
            return part
        end
        local centre = Vector3.new(200, 40, 200)
        for _, way in { 1, -1 } do
            local floor = block(Vector3.new(20, 2, 20), CFrame.fromMatrix(centre, Vector3.new(way, 0, 0), Vector3.new(0, 1, 0), Vector3.new(0, 0, way)))
            for _, x in { 2.5, -2.5 } do
                for _, z in { 2.5, -2.5 } do
                    local part = block(Vector3.new(2, 1, 2), CFrame.new(-100, 120, -110))
                    local d = Instance.new("Dragger")
                    d:MouseDown(part, Vector3.zero, { part })
                    d:MouseMove(Ray.new(centre + Vector3.new(x, 160, z), Vector3.new(0, -300, 0)))
                    local at = part.Position - centre
                    print(at.X, at.Z)
                    d:Destroy()
                    part:Destroy()
                end
            end
            floor:Destroy()
        end
        "#,
        1,
        &[
            "3 2", "3 -3", "-2 2", "-2 -3", "2 3", "2 -2", "-3 3", "-3 -2",
        ],
    );
}
