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
            assert(c.SolidMaterial[1][1][2] == sand and math.abs(c.SolidOccupancy[1][1][2] - 127/255) < 1e-6)
            assert(c.SolidMaterial[2][1][1] == air and c.SolidOccupancy[2][1][1] == 0)
            assert(c.LiquidOccupancy[1][1][1] == 0 and math.abs(c.LiquidOccupancy[1][1][2] - 63/255) < 1e-6)
            assert(math.abs(c.LiquidOccupancy[2][1][1] - 191/255) < 1e-6)
            local m,o = t:ReadVoxels(r,4)
            assert(m[2][1][1] == Enum.Material.Water and o[2][1][1] == 191/256)
            c.SolidMaterial[1][1][1] = air
            local only = t:ReadVoxelChannels(r,4,{"SolidMaterialIndex"})
            assert(only.SolidMaterial == nil and only.SolidMaterialIndex[1][1][1] ~= 0)
            t:WriteVoxelChannels(r,4,{SolidOccupancy={{{1,1}},{{0,0.5}}}})
            t:WriteVoxelChannels(r,4,{SolidMaterialIndex=only.SolidMaterialIndex})
            c = t:ReadVoxelChannels(r,4,{"SolidMaterial","LiquidOccupancy"})
            assert(c.SolidMaterial[1][1][2] == sand and c.LiquidOccupancy[1][1][2] == 0)
            assert(c.SolidMaterial[1][1][1] == rock and math.abs(c.LiquidOccupancy[2][1][1] - 191/255) < 1e-6)
            t:WriteVoxelChannels(r,4,{LiquidOccupancy={{{0,0}},{{0,0.5}}}})
            c = t:ReadVoxelChannels(r,4,{"SolidOccupancy","LiquidOccupancy"})
            assert(math.abs(c.SolidOccupancy[2][1][2] - 127/255) < 1e-6)
            assert(math.abs(c.LiquidOccupancy[2][1][2] - 127/255) < 1e-6)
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
        denied({SolidOccupancy={{{0},{"x"}}}})
        denied({SolidMaterial={{{rock},{"Rock"}}}})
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
fn writing_channels_answers_as_studio_does() {
    let dm = Server::new(&Options::default()).unwrap();
    dm.run_extra_script(
        r#"
        local t = workspace.Terrain
        local low, high = Vector3.new(2800, 400, 2800), Vector3.new(2808, 404, 2808)
        local region = Region3.new(low, high)
        local M = Enum.Material
        local function grid(a, b, c, d)
            return { { { a, b } }, { { c, d } } }
        end
        local function cells()
            local data = t:ReadVoxelChannels(region, 4, { "SolidMaterial", "SolidOccupancy", "LiquidOccupancy" })
            for _, name in { "SolidMaterial", "SolidOccupancy", "LiquidOccupancy" } do
                local out = {}
                for x = 1, 2 do
                    for z = 1, 2 do
                        local v = data[name][x][1][z]
                        table.insert(out, typeof(v) == "EnumItem" and v.Name or tostring(math.round(v * 1000) / 1000))
                    end
                end
                print(name, table.concat(out, " "))
            end
        end
        local function write(channels, where)
            local ok, err = pcall(t.WriteVoxelChannels, t, where or region, 4, channels)
            if not ok then
                print(err)
            end
        end
        local function clear()
            t:FillRegion(region, 4, M.Air)
        end
        write({ SolidMaterial = grid(M.Grass, M.Rock, M.Sand, M.Air), SolidOccupancy = grid(1, 0.5, 0.25, 1) })
        write({ LiquidOccupancy = grid(0, 0.5, 1, 1) })
        cells()
        clear()
        write({ SolidMaterial = grid(M.Water, M.Water, M.Grass, M.Air), SolidOccupancy = grid(1, 0.5, 1, 0) })
        cells()
        clear()
        write({ SolidMaterialIndex = grid(1, 2, 3, 0), SolidOccupancy = grid(1, 1, 1, 1) })
        cells()
        clear()
        write({ SolidMaterial = grid(M.Plastic, M.Grass, M.Grass, M.Grass), SolidOccupancy = grid(-1, 2, 0 / 0, 1) })
        cells()
        write({ SolidMaterial = grid(M.Grass, M.Grass, M.Grass, M.Grass), SolidMaterialIndex = grid(1, 1, 1, 1) })
        write({})
        write({ Nope = grid(1, 1, 1, 1), LiquidOccupancy = grid(1, 1, 1, 1) })
        write({ LiquidOccupancy = { { { 1 } } } })
        write({ LiquidOccupancy = grid("a", 1, 1, 1) })
        write({ SolidMaterial = grid("Grass", M.Grass, M.Grass, M.Grass) })
        write({ LiquidOccupancy = 5 })
        write({ LiquidOccupancy = grid(1, 1, 1, 1) }, "abc")
        write(nil)
        write("SolidOccupancy")
        write(t:ReadVoxelChannels(region, 4, { "SolidOccupancy" }))
        clear()
        write({ SolidMaterial = grid(M.Grass, M.Grass, M.Grass, M.Grass), SolidOccupancy = grid(1, 1, 1, 1) }, Region3.new(low + Vector3.xAxis, high + Vector3.xAxis))
        cells()
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&dm),
        [
            "SolidMaterial Grass Rock Sand Air",
            "SolidOccupancy 1 0.498 0.247 0",
            "LiquidOccupancy 0 0.498 1 1",
            "SolidMaterial Air Air Grass Air",
            "SolidOccupancy 0 0 1 0",
            "LiquidOccupancy 1 0.498 0 0",
            "SolidMaterial Air Grass Slate Air",
            "SolidOccupancy 0 1 1 0",
            "LiquidOccupancy 1 0 0 0",
            "SolidMaterial Grass Grass Air Grass",
            "SolidOccupancy 0.004 0.996 0 1",
            "LiquidOccupancy 0 0 0 0",
            "Cannot specify both SolidMaterial and SolidMaterialIndex in the same write",
            "No valid channel data provided",
            "Unknown channel id 'Nope'",
            "Array of size 3 expected for X dimension",
            "invalid argument #-1 (number expected, got string)",
            "Enum.Material expected, got string",
            "Value of channel 'LiquidOccupancy' is not a table",
            "Argument 1 must be a Region3",
            "Argument 3 must be a dictionary in channel ids",
            "Argument 3 must be a dictionary in channel ids",
            "Unknown channel id 'Size'",
            "SolidMaterial Grass Grass Grass Grass",
            "SolidOccupancy 1 1 1 1",
            "LiquidOccupancy 0 0 0 0",
        ],
    );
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
        assert(not ok and err == "Unable to set property MaxExtents, type Region3int16", err)
        print("done")
        "#,
    )
    .unwrap();
    assert_eq!(lines(&dm), ["done"]);
}
