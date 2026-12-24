//! The Terrain API through scripts: edits are seen at once by queries and
//! reads, and reach `SmoothGrid` at the end of the frame.

use crate::tests::*;

fn smooth_grid(s: &Server) -> rook_terrain::Grid {
    let w = s.runtime().world();
    let ws = w.dom.find_service("Workspace").unwrap();
    let terrain = w.dom.find_first_child_of_class(ws, "Terrain").unwrap();
    match w.dom.binary_property(terrain, "SmoothGrid") {
        Some(bytes) => rook_terrain::Grid::decode(&bytes).unwrap(),
        None => rook_terrain::Grid::new(),
    }
}

/// Reads see an edit at once; collision and `SmoothGrid` at the end of
/// the frame (Studio's rays find a fill 2 frames later).
#[test]
fn edits_collide_from_the_next_frame_and_reach_smooth_grid() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    let run = |s: &mut Server, source: &str| {
        let prelude = "local T = workspace.Terrain
            local function ray() return workspace:Raycast(Vector3.new(2, 60, 2), Vector3.new(0, -100, 0)) end
";
        s.run_extra_script(&format!("{prelude}{source}")).unwrap();
        lines(s)
    };
    let filled = run(
        &mut s,
        r#"
        T:FillBlock(CFrame.new(0, 42, 0), Vector3.new(64, 4, 64), Enum.Material.Grass)
        print(ray())
        local m, o = T:ReadVoxels(Region3.new(Vector3.new(0, 40, 0), Vector3.new(8, 44, 4)), 4)
        print(m.Size, m[1][1][1], o[2][1][1])
        print(T:GetCell(5, 10, 5))
        print(pcall(T.FillBlock, T, CFrame.new(), Vector3.new(-1, 1, 1), Enum.Material.Rock))
        print(pcall(T.ReadVoxels, T, Region3.new(Vector3.zero, Vector3.one * 4), 2))
        print(pcall(T.ReadVoxels, T, 5, 4))
        "#,
    );
    assert_eq!(
        filled,
        [
            "nil",
            "2, 1, 1 Enum.Material.Grass 1",
            "Enum.CellMaterial.Grass Enum.CellBlock.Solid Enum.CellOrientation.NegZ",
            "false Extents cannot be empty",
            "false Resolution has to be 4",
            "false Argument 1 missing or nil",
        ]
    );
    assert!(smooth_grid(&s).is_empty());
    s.step();
    assert_eq!(
        smooth_grid(&s).voxel(glam::IVec3::new(5, 10, 5)).material,
        rook_terrain::TerrainMaterial::Grass
    );
    let carved = run(
        &mut s,
        r#"
        local hit = ray()
        print(hit.Instance == T, hit.Material, hit.Position.Y > 43)
        T:FillBall(Vector3.new(2, 42, 2), 6, Enum.Material.Air)
        print(ray() ~= nil)
        "#,
    );
    assert_eq!(carved, ["true Enum.Material.Grass true", "true"]);
    s.step();
    assert_eq!(run(&mut s, "print(ray())"), ["nil"]);
    assert_eq!(
        smooth_grid(&s).voxel(glam::IVec3::new(0, 10, 0)),
        rook_terrain::Voxel::AIR
    );
}

#[test]
fn regions_and_colors() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.run_extra_script(
        r#"
        local T = workspace.Terrain
        T:WriteVoxels(Region3.new(Vector3.zero, Vector3.new(8, 4, 4)), 4,
            {{{Enum.Material.Rock}}, {{Enum.Material.Sand}}}, {{{0.5}}, {{1}}})
        local r = T:CopyRegion(Region3int16.new(Vector3int16.new(0, 0, 0), Vector3int16.new(2, 0, 0)))
        print(r.ClassName, r.SizeInCells, r.IsSmooth)
        T:PasteRegion(r, Vector3int16.new(10, 0, 0), true)
        local m, o = T:ReadVoxels(Region3.new(Vector3.new(40, 0, 0), Vector3.new(52, 4, 4)), 4)
        print(m[1][1][1], o[1][1][1], m[2][1][1], m[3][1][1])
        print(pcall(T.WriteVoxels, T, Region3.new(Vector3.zero, Vector3.new(8, 4, 4)), 4, {{{Enum.Material.Rock}}}, {{{1}}}))
        print(pcall(T.CopyRegion, T, Region3int16.new(Vector3int16.new(1, 0, 0), Vector3int16.new(0, 0, 0))))
        print(pcall(T.PasteRegion, T, nil, Vector3int16.new(0, 0, 0), false))
        T:SetMaterialColor(Enum.Material.Rock, Color3.new(1, 0, 0))
        print(T:GetMaterialColor(Enum.Material.Rock))
        print(pcall(T.GetMaterialColor, T, Enum.Material.Water))
        print(pcall(T.GetMaterialColor, T, Enum.Material.Plastic))
        print(T:CellCenterToWorld(1, 2, 3), T:WorldToCell(Vector3.new(5, -1, 9.9)))
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&s),
        [
            "TerrainRegion 3, 1, 1 true",
            "Enum.Material.Rock 0.5 Enum.Material.Sand Enum.Material.Air",
            "false Bad argument materials to 'WriteVoxels' (2x1x1 array expected)",
            "false The region can not be empty or inverted.",
            "false region has to be a TerrainRegion",
            "1, 0, 0",
            "false Unsupported terrain material",
            "false Invalid terrain material",
            "6, 10, 14 1, -1, 2",
        ]
    );
}

#[test]
fn channel_changes_invalidate_collision_and_update_serialized_terrain() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    let run = |s: &Server, body: &str| {
        let script = r#"
            local t = workspace.Terrain
            local r = Region3.new(Vector3.new(-12,40,-12),Vector3.new(12,44,12))
            local function array(value)
                local rows = {}
                for x = 1,6 do rows[x] = {table.create(6,value)} end
                return rows
            end
            local function ray()
                return workspace:Raycast(Vector3.new(2,60,2), Vector3.new(0,-40,0))
            end
        "#;
        s.run_extra_script(&format!("{script}{body}")).unwrap();
        lines(s)
    };
    assert_eq!(
        run(
            &s,
            r#"
        t:WriteVoxelChannels(r,4,{SolidMaterial=array(Enum.Material.Rock),SolidOccupancy=array(1)})
        print(t:ReadVoxelChannels(r,4,{"SolidOccupancy"}).SolidOccupancy[4][1][4])
    "#
        ),
        ["1"]
    );
    s.step();
    let center = glam::IVec3::new(0, 10, 0);
    assert_eq!(
        smooth_grid(&s).voxel(center).material,
        rook_terrain::TerrainMaterial::Rock
    );
    assert_eq!(
        run(
            &s,
            r#"
        local hit = ray()
        print(hit.Instance == t,hit.Material)
        t:WriteVoxelChannels(r,4,{SolidOccupancy=array(0.5),LiquidOccupancy=array(0.25)})
    "#
        ),
        ["true Enum.Material.Rock"]
    );
    s.step();
    let mixed = smooth_grid(&s).voxel(center);
    assert_eq!((mixed.fill(), mixed.water_fill()), (127.0 / 256.0, 0.25));
    assert!(
        run(
            &s,
            r#"
        t:WriteVoxelChannels(r,4,{SolidOccupancy=array(0), LiquidOccupancy=array(0)})
    "#
        )
        .is_empty()
    );
    s.step();
    assert_eq!(run(&s, "print(ray())"), ["nil"]);
    assert_eq!(smooth_grid(&s).voxel(center), rook_terrain::Voxel::AIR);
}

#[test]
fn a_dragger_meets_terrain_at_its_voxels() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.run_extra_script(
        r#"
        local t = workspace.Terrain
        t:FillBlock(CFrame.new(0, 8, 0), Vector3.new(64, 24, 64), Enum.Material.Grass)
        t:FillBlock(CFrame.new(-50, 12, 100), Vector3.new(24, 24, 24), Enum.Material.Grass)
        local ground = Instance.new("Part")
        ground.Size = Vector3.new(60, 2, 60)
        ground.Anchored = true
        ground.CFrame = CFrame.new(-60, -1, 100)
        ground.Parent = workspace
        "#,
    )
    .unwrap();
    s.step();
    s.step();
    s.run_extra_script(
        r#"
        local function part(size, at)
            local p = Instance.new("Part")
            p.Size = size
            p.Anchored = true
            p.CFrame = CFrame.new(at)
            p.Parent = workspace
            return p
        end
        local function drag(p, x, z)
            local d = Instance.new("Dragger")
            d:MouseDown(p, Vector3.zero, { p })
            d:MouseMove(Ray.new(Vector3.new(x, 100, z), Vector3.new(0, -200, 0)))
            d:MouseUp()
        end
        local top = workspace:Raycast(Vector3.new(0, 100, 0), Vector3.new(0, -200, 0)).Position.Y
        local resting = part(Vector3.new(2, 2, 2), Vector3.new(-10, 60, -10))
        drag(resting, 0, 0)
        print("rests", math.abs(resting.Position.Y - (top + 1)) <= 0.2)
        local beside = part(Vector3.new(16, 2, 16), Vector3.new(-90, 40, 100))
        drag(beside, -68, 100)
        print("blocked", beside.Position)
        "#,
    )
    .unwrap();
    assert_eq!(lines(&s), ["rests true", "blocked -90, 40, 100"]);
}

#[test]
fn voxel_calls_answer_as_studio_does() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.run_extra_script(
        r#"
        local T = workspace.Terrain
        local one = Region3.new(Vector3.zero, Vector3.new(4, 4, 4))
        local rock, full = {{{Enum.Material.Rock}}}, {{{1}}}
        for _, occupancy in {1e-9, 0/0, math.huge} do
            T:WriteVoxels(one, 4, rock, {{{occupancy}}})
            local m, o = T:ReadVoxels(one, 4)
            print(m[1][1][1].Name, o[1][1][1])
        end
        for _, call in {
            function() T:WriteVoxels("x", 4, rock, full) end,
            function() T:WriteVoxels(one, 4, rock) end,
            function() T:ReadVoxels(one, "4") end,
            function() T:SetMaterialColor() end,
            function() T:SetMaterialColor("x", Color3.new()) end,
            function() T:ReadVoxelsAsync_beta() end,
            function() T:ClearVoxelsAsync_beta(one) end,
        } do
            local _, why = pcall(call)
            print(why)
        end
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&s),
        [
            "Rock 0.00390625",
            "Air 0",
            "Air 0",
            "Argument 1 missing or nil",
            "Argument 4 missing or nil",
            "Argument 2 missing or nil",
            "Argument 1 missing or nil",
            "Unable to cast string to Material",
            "Beta is not enabled",
            "Beta is not enabled",
        ]
    );
}

#[test]
fn casts_on_flat_terrain_report_the_middle_of_the_contact() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.run_extra_script("workspace.Terrain:FillBlock(CFrame.new(0, 0, 0), Vector3.new(32, 8, 32), Enum.Material.Grass)")
        .unwrap();
    s.step();
    s.step();
    s.run_extra_script(
        r#"
        local from, down = CFrame.new(2, 20, 2), Vector3.new(0, -40, 0)
        local turned = workspace:Blockcast(from * CFrame.Angles(0, 0, math.rad(45)), Vector3.new(4, 4, 4), down)
        print(turned.Position.X, turned.Position.Z)
        local tool = Instance.new("WedgePart")
        tool.Size = Vector3.new(4, 4, 4)
        tool.Anchored = true
        tool.CFrame = from
        tool.Parent = workspace
        local wedge = workspace:Shapecast(tool, down)
        print(wedge.Position.X, wedge.Position.Z, wedge.Normal.Y)
        "#,
    )
    .unwrap();
    assert_eq!(lines(&s), ["2 2", "2 2 1"]);
}

#[test]
fn channel_occupancy_converts_as_studio_does() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.run_extra_script(
        r#"
        local T = workspace.Terrain
        local one = Region3.new(Vector3.zero, Vector3.new(4, 4, 4))
        local rock = {{{Enum.Material.Rock}}}
        local function seen()
            local _, o = T:ReadVoxels(one, 4)
            local c = T:ReadVoxelChannels(one, 4, {"SolidOccupancy", "LiquidOccupancy"})
            print(math.round(o[1][1][1] * 256), math.round(c.SolidOccupancy[1][1][1] * 255), math.round(c.LiquidOccupancy[1][1][1] * 255))
        end
        for _, row in {{1, 0}, {127, 0}, {255, 0}, {127, 255}, {0, 63}} do
            T:WriteVoxelChannels(one, 4, {
                SolidMaterial = rock,
                SolidOccupancy = {{{row[1] / 255}}},
                LiquidOccupancy = {{{row[2] / 255}}},
            })
            seen()
        end
        T:WriteVoxels(one, 4, rock, {{{0.5}}})
        seen()
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&s),
        [
            "1 1 0",
            "127 127 0",
            "256 255 0",
            "127 127 255",
            "63 0 63",
            "128 128 0",
        ]
    );
}
