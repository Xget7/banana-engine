use crate::tests::*;

#[test]
fn voxel_channels_merge_partial_writes_and_preserve_mixed_water() {
    let server = Server::new(&Options::default()).unwrap();
    let mut session = Session::new(server, Options::default());
    let index = session.join("TerrainTester", 10).unwrap();
    for dm in [session.server(), session.client(index).unwrap()] {
        dm.run_extra_script(
            r#"
            local t = workspace.Terrain
            local r = Region3.new(Vector3.new(-4, 8, 0), Vector3.new(4, 12, 8))
            local rock, sand, air = Enum.Material.Rock, Enum.Material.Sand, Enum.Material.Air
            t:WriteVoxelChannels(r,4,{
                SolidMaterial = {{{rock,sand}}, {{air,rock}}},
                SolidOccupancy = {{{1,0.5}}, {{0,0.25}}},
                LiquidOccupancy = {{{0.5,0.25}}, {{0.75,0}}},
            })
            local c = t:ReadVoxelChannels(r,4,{"SolidMaterial","SolidOccupancy","LiquidOccupancy"})
            assert(c.Size == Vector3.new(2,1,2))
            assert(c.SolidMaterial[1][1][2] == sand and c.SolidOccupancy[1][1][2] == 0.5)
            assert(c.SolidMaterial[2][1][1] == air and c.SolidOccupancy[2][1][1] == 0)
            assert(c.LiquidOccupancy[1][1][1] == 0 and c.LiquidOccupancy[1][1][2] == 0.25)
            assert(c.LiquidOccupancy[2][1][1] == 0.75)
            local m,o = t:ReadVoxels(r,4)
            assert(m[2][1][1] == Enum.Material.Water and o[2][1][1] == 0.75)
            c.SolidMaterial[1][1][1] = air
            local only = t:ReadVoxelChannels(r,4,{"SolidMaterialIndex"})
            assert(only.SolidMaterial == nil and only.SolidMaterialIndex[1][1][1] ~= 0)
            t:WriteVoxelChannels(r,4,{SolidOccupancy={{{1,1}},{{0,0.5}}}})
            t:WriteVoxelChannels(r,4,{SolidMaterialIndex=only.SolidMaterialIndex})
            c = t:ReadVoxelChannels(r,4,{"SolidMaterial","LiquidOccupancy"})
            assert(c.SolidMaterial[1][1][2] == sand and c.LiquidOccupancy[1][1][2] == 0)
            assert(c.SolidMaterial[1][1][1] == rock and c.LiquidOccupancy[2][1][1] == 0.75)
            t:WriteVoxelChannels(r,4,{LiquidOccupancy={{{0,0}},{{0,0.5}}}})
            c = t:ReadVoxelChannels(r,4,{"SolidOccupancy","LiquidOccupancy"})
            assert(c.SolidOccupancy[2][1][2] == 0.5 and c.LiquidOccupancy[2][1][2] == 0.5)
            assert(c.LiquidOccupancy[2][1][1] == 0)
            print("roundtrip")
        "#,
        )
        .unwrap();
        assert_eq!(lines(dm), ["roundtrip"]);
    }
}

#[test]
fn voxel_channels_reject_invalid_regions_and_arrays_before_writing() {
    let dm = Server::new(&Options::default()).unwrap();
    dm.run_extra_script(r#"
        local t = workspace.Terrain
        local r = Region3.new(Vector3.zero,Vector3.new(4,8,4))
        local rock = Enum.Material.Rock
        t:WriteVoxels(r,4,{{{rock},{rock}}},{{{0.5},{1}}})
        local function denied(input)
            assert(not pcall(function() t:WriteVoxelChannels(r,4,input) end))
            local m,o = t:ReadVoxels(r,4)
            assert(m[1][1][1] == rock and m[1][2][1] == rock and o[1][1][1] == 0.5 and o[1][2][1] == 1)
        end
        denied({SolidOccupancy={{{0},{0/0}}}})
        denied({SolidOccupancy={{{0},{1.1}}}})
        denied({SolidMaterial={{{rock},{Enum.Material.Water}}}})
        denied({SolidMaterial={{{rock},{rock}}},SolidMaterialIndex={{{2},{3}}}})
        denied({SolidMaterialIndex={{{2},{63}}}})
        denied({SolidMaterialIndex={{{0},{4.2}}}})
        denied({SolidMaterialIndex={{{0},{64}}}})
        denied({LiquidOccupancy={{{0}}},SolidOccupancy={{{0},{0}}}})
        denied({Unknown={}})
        denied({})
        for _, args in {
            {r,2,{"SolidMaterial"}},
            {Region3.new(Vector3.zero,Vector3.one*5),4,{"SolidMaterial"}},
            {Region3.new(Vector3.zero,Vector3.one*1024),4,{"SolidOccupancy"}},
            {r,4,{"Unknown"}}, {r,4,{}}
        } do
            assert(not pcall(function() t:ReadVoxelChannels(table.unpack(args)) end))
        end
        print("atomic")
    "#).unwrap();
    assert_eq!(lines(&dm), ["atomic"]);
}

#[test]
fn reading_channels_reports_studio_errors() {
    let mut dm = Server::new(&Options::default()).unwrap();
    dm.start();
    dm.run_extra_script(
        r#"
        local t = workspace.Terrain
        local r = Region3.new(Vector3.zero, Vector3.new(8, 4, 8))
        print(pcall(function() return t:ReadVoxelChannels() end))
        print(pcall(function() return t:ReadVoxelChannels(r, 4, nil) end))
        print(pcall(function() return t:ReadVoxelChannels(r, 4, "SolidMaterial") end))
        print(pcall(function() return t:ReadVoxelChannels(r, 4, {}) end))
        print(pcall(function() return t:ReadVoxelChannels(r, 4, { "Unknown" }) end))
        local both = t:ReadVoxelChannels(r, 4, { "SolidMaterial", "SolidMaterialIndex" })
        print(both.SolidMaterial[1][1][1], both.SolidMaterialIndex[1][1][1])
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&dm),
        [
            "false Argument 1 must be a Region3",
            "false Argument 3 must be array of channel ids",
            "false Argument 3 must be array of channel ids",
            "false Argument 3 must be array of channel ids",
            "false Unknown channel id 'Unknown'",
            "Enum.Material.Air 0",
        ]
    );
}

#[test]
fn voxel_channels_are_written_back_as_they_were_read() {
    let dm = Server::new(&Options::default()).unwrap();
    dm.run_extra_script(
        r#"
        local terrain = workspace.Terrain
        local region = Region3.new(Vector3.zero, Vector3.new(8, 4, 8))
        terrain:FillRegion(region, 4, Enum.Material.Grass)
        local names = { "SolidMaterial", "SolidOccupancy", "LiquidOccupancy" }
        local cells = terrain:ReadVoxelChannels(region, 4, names)
        terrain:FillRegion(region, 4, Enum.Material.Air)
        terrain:WriteVoxelChannels(region, 4, cells)
        assert(terrain:ReadVoxelChannels(region, 4, names).SolidMaterial[2][1][2] == Enum.Material.Grass)
        local ok, err = pcall(terrain.WriteVoxelChannels, terrain, region, 4, { Size = cells.Size })
        assert(not ok and err == "Expected one or more voxel channels", err)
        ok, err = pcall(terrain.WriteVoxelChannels, terrain, region, 4, { Nope = {} })
        assert(not ok and err == "Unknown voxel channel 'Nope'", err)
        print("done")
        "#,
    )
    .unwrap();
    assert_eq!(lines(&dm), ["done"]);
}

#[test]
fn terrain_reports_the_largest_editable_region() {
    let dm = Server::new(&Options::default()).unwrap();
    dm.run_extra_script(
        r#"
        local extents = workspace.Terrain.MaxExtents
        assert(typeof(extents) == "Region3int16")
        assert(extents.Min == Vector3int16.new(-32000, -32000, -32000), tostring(extents.Min))
        assert(extents.Max == Vector3int16.new(32000, 32000, 32000), tostring(extents.Max))
        local ok, err = pcall(function() workspace.Terrain.MaxExtents = extents end)
        assert(not ok and err == "Unable to assign property MaxExtents. Property is read only", err)
        print("done")
        "#,
    )
    .unwrap();
    assert_eq!(lines(&dm), ["done"]);
}
