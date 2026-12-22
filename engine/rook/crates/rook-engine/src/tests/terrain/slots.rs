//! Material slots: defaults from the grid, script overrides, isolation and
//! the documented refusals (`docs/behavior/terrain/material-slots.md`).

use crate::tests::*;

/// A MaterialVariant a plugin or place would add: scripts cannot write
/// `BaseMaterial`.
fn add_variant(s: &Server, name: &str, base: rook_types::Material) {
    let mut w = s.runtime.world_mut();
    let service = w.dom.get_service("MaterialService").unwrap();
    let variant = w.dom.create_by_name("MaterialVariant").unwrap();
    w.dom.set_name(variant, name.into()).unwrap();
    w.dom
        .set_property_by_name(variant, "BaseMaterial", Value::Enum(base.value()))
        .unwrap();
    w.dom.set_parent(variant, Some(service)).unwrap();
}

#[test]
fn material_slots_read_defaults_and_round_trip_overrides() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    add_variant(&s, "Mossy", rook_types::Material::Rock);
    s.run_extra_script(
        r#"
        local T = workspace.Terrain
        local function same(a, b) assert(a == b, tostring(a) .. " ~= " .. tostring(b)) end
        local air, airVariant, airColor = T:GetMaterialSlot(0)
        same(air, Enum.Material.Air)
        same(airVariant, "")
        same(typeof(airColor), "Color3")
        same(T:GetMaterialSlot(1), Enum.Material.Water)
        local grass, grassVariant, grassColor = T:GetMaterialSlot(2)
        same(grass, Enum.Material.Grass)
        same(grassVariant, "")
        same(grassColor, T:GetMaterialColor(Enum.Material.Grass))
        same(T:GetMaterialSlot(22), Enum.Material.Pavement)
        same(select('#', T:GetMaterialSlot(23)), 0)

        T:SetMaterialColor(Enum.Material.Grass, Color3.new(1, 0, 0))
        same(select(3, T:GetMaterialSlot(2)), Color3.new(1, 0, 0))

        T:SetMaterialSlot(23, Enum.Material.Rock, "", Color3.new(0, 1, 0))
        local rock, rockVariant, rockColor = T:GetMaterialSlot(23)
        same(rock, Enum.Material.Rock)
        same(rockVariant, "")
        same(rockColor, Color3.new(0, 1, 0))
        same(select('#', T:GetMaterialSlot(24)), 0)
        same(T:GetMaterialSlot(22), Enum.Material.Pavement)
        T:ResetMaterialSlot(23)
        same(select('#', T:GetMaterialSlot(23)), 0)

        T:SetMaterialSlot(24, Enum.Material.Rock, "Mossy", Color3.new(0, 0, 1))
        same(select(2, T:GetMaterialSlot(24)), "Mossy")

        T:SetMaterialSlot(2, Enum.Material.Sand, "", Color3.new(1, 1, 1))
        same(T:GetMaterialSlot(2), Enum.Material.Sand)
        T:ResetMaterialSlot(2)
        same(select('#', T:GetMaterialSlot(2)), 0)
        print("slots")
        "#,
    )
    .unwrap();
    assert_eq!(lines(&s), ["slots"]);
}

#[test]
fn material_slots_refuse_invalid_inputs_and_keep_their_state() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    add_variant(&s, "BrickOnly", rook_types::Material::Brick);
    s.run_extra_script(
        r#"
        local T = workspace.Terrain
        local function denied(f, ...)
            local ok = pcall(f, ...)
            assert(not ok)
        end
        denied(T.GetMaterialSlot, T, -1)
        denied(T.GetMaterialSlot, T, 64)
        denied(T.GetMaterialSlot, T)
        denied(T.GetMaterialSlot, T, {})
        denied(T.GetMaterialSlot, T, 0 / 0)
        denied(T.GetMaterialSlot, T, math.huge)
        denied(T.SetMaterialSlot, T, 0, Enum.Material.Grass, "", Color3.new())
        denied(T.SetMaterialSlot, T, 1, Enum.Material.Water, "", Color3.new())
        denied(T.SetMaterialSlot, T, 64, Enum.Material.Grass, "", Color3.new())
        denied(T.SetMaterialSlot, T, 2, Enum.Material.Air, "", Color3.new())
        denied(T.SetMaterialSlot, T, 2, Enum.Material.Water, "", Color3.new())
        denied(T.SetMaterialSlot, T, 2, Enum.Material.Plastic, "", Color3.new())
        denied(T.SetMaterialSlot, T, 2, Enum.Material.Grass, "Nope", Color3.new())
        denied(T.SetMaterialSlot, T, 2, Enum.Material.Grass, "", "red")
        denied(T.SetMaterialSlot, T, 2, Enum.Material.Grass, "BrickOnly", Color3.new())
        denied(T.ResetMaterialSlot, T, 0)
        denied(T.ResetMaterialSlot, T, 1)
        denied(T.ResetMaterialSlot, T, 64)
        assert(T:GetMaterialSlot(2) == Enum.Material.Grass)
        assert(select('#', T:GetMaterialSlot(23)) == 0)
        print("denied")
        "#,
    )
    .unwrap();
    assert_eq!(lines(&s), ["denied"]);
}

#[test]
fn material_slots_are_per_terrain() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    {
        let mut w = s.runtime.world_mut();
        let workspace = w.dom.find_service("Workspace").unwrap();
        let other = w.dom.create_by_name("Terrain").unwrap();
        w.dom.set_name(other, "OtherTerrain".into()).unwrap();
        w.dom.set_parent(other, Some(workspace)).unwrap();
    }
    s.run_extra_script(
        r#"
        local a = workspace.Terrain
        local b = workspace.OtherTerrain
        assert(a ~= b)
        a:SetMaterialSlot(23, Enum.Material.Rock, "", Color3.new(1, 0, 0))
        assert(b:GetMaterialSlot(23) == nil)
        b:SetMaterialSlot(23, Enum.Material.Sand, "", Color3.new(0, 1, 0))
        assert(a:GetMaterialSlot(23) == Enum.Material.Rock)
        assert(b:GetMaterialSlot(23) == Enum.Material.Sand)
        a:SetMaterialColor(Enum.Material.Grass, Color3.new(1, 0, 0))
        assert(select(3, a:GetMaterialSlot(2)) == Color3.new(1, 0, 0))
        assert(select(3, b:GetMaterialSlot(2)) == b:GetMaterialColor(Enum.Material.Grass))
        a:ResetMaterialSlot(23)
        assert(select('#', a:GetMaterialSlot(23)) == 0)
        assert(b:GetMaterialSlot(23) == Enum.Material.Sand)
        print("isolated")
        "#,
    )
    .unwrap();
    assert_eq!(lines(&s), ["isolated"]);
}

/// Replays the Studio 0.751.0.7511598 `probes/terrain` capture: every slot,
/// then the invalid controls.
#[test]
fn material_slots_match_the_studio_terrain_probe() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.run_extra_script(
        r#"
        local T = workspace.Terrain
        local function range_error(i)
            local ok, err = pcall(T.GetMaterialSlot, T, i)
            assert(not ok)
            assert(err == "slotIndex is out of range", tostring(err))
        end
        for i = 0, 22 do assert(select('#', T:GetMaterialSlot(i)) == 3) end
        for i = 23, 63 do assert(select('#', T:GetMaterialSlot(i)) == 0) end
        range_error(-1)
        range_error(64)
        assert(T:GetMaterialSlot(2.5) == Enum.Material.Slate)
        assert(T:GetMaterialSlot(3.9) == Enum.Material.Concrete)
        local ok, err = pcall(T.GetMaterialSlot, T, "bad")
        assert(not ok and err == "Unable to cast string to int", tostring(err))
        assert(T:GetMaterialSlot(false) == Enum.Material.Air)
        local missing, message = pcall(T.GetMaterialSlot, T)
        assert(not missing and message == "Argument 1 missing or nil", tostring(message))
        print("terrain-probe")
        "#,
    )
    .unwrap();
    assert_eq!(lines(&s), ["terrain-probe"]);
}

/// Replays the Studio 0.751.0.7511598 `probes/rounding` capture: `int`
/// casts round to nearest, ties away from zero, after string and boolean
/// conversion.
#[test]
fn material_slots_round_indices_like_the_studio_rounding_probe() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.run_extra_script(
        r#"
        local T = workspace.Terrain
        local function count(i) return select('#', T:GetMaterialSlot(i)) end
        local function material(i) return T:GetMaterialSlot(i) end
        local function range_error(i)
            local ok, err = pcall(T.GetMaterialSlot, T, i)
            assert(not ok)
            assert(err == "slotIndex is out of range", tostring(err))
        end
        range_error(-0.6)
        range_error(-0.5)
        assert(material(-0.49) == Enum.Material.Air)
        assert(material(0.49) == Enum.Material.Air)
        assert(material(0.5) == Enum.Material.Water)
        assert(material(1.5) == Enum.Material.Grass)
        assert(material(2.49) == Enum.Material.Grass)
        assert(material(2.5) == Enum.Material.Slate)
        assert(material(2.51) == Enum.Material.Slate)
        assert(count(63.49) == 0)
        range_error(63.5)
        assert(material(true) == Enum.Material.Water)
        assert(material(false) == Enum.Material.Air)
        assert(material("2") == Enum.Material.Grass)
        assert(material("2.6") == Enum.Material.Slate)
        print("rounding-probe")
        "#,
    )
    .unwrap();
    assert_eq!(lines(&s), ["rounding-probe"]);
}

#[test]
fn reserved_slot_methods_stay_denied_to_game_scripts() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.run_extra_script(
        r#"
        local T = workspace.Terrain
        local ok, err = pcall(function() return T:IsMaterialSlotInvalid(2) end)
        assert(not ok and string.find(err, "lacking capability", 1, true), err)
        local fill = pcall(function() T:FillBlockSlot(CFrame.new(), Vector3.one, 2) end)
        assert(not fill)
        print("reserved")
        "#,
    )
    .unwrap();
    assert_eq!(lines(&s), ["reserved"]);
}

#[test]
fn material_slots_report_studio_errors() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.run_extra_script(
        r#"
        local T = workspace.Terrain
        local red = Color3.new(1, 0, 0)
        for _, index in { 0, 1, -1, 64 } do
            print(index, pcall(function() T:SetMaterialSlot(index, Enum.Material.Sand, "", red) end))
            print(index, pcall(function() T:ResetMaterialSlot(index) end))
        end
        for _, name in { "Air", "Water", "Plastic" } do
            print(name, pcall(function() T:SetMaterialSlot(30, Enum.Material[name], "", red) end))
        end
        print("variant", pcall(function() T:SetMaterialSlot(30, Enum.Material.Sand, "Nope", red) end))
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&s),
        [
            "0 false Air and water slots cannot be set",
            "0 false Air and water slots cannot be reset",
            "1 false Air and water slots cannot be set",
            "1 false Air and water slots cannot be reset",
            "-1 false slotIndex is out of range",
            "-1 false slotIndex is out of range",
            "64 false slotIndex is out of range",
            "64 false slotIndex is out of range",
            "Air false Custom air and water slots cannot be set",
            "Water false Custom air and water slots cannot be set",
            "Plastic false baseMaterial is not a terrain material",
            "variant false MaterialVariant 'Nope' not found for the specified base material",
        ]
    );
}

#[test]
fn material_slots_replicate_from_the_server() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Slots",
        r#"
        local T = workspace.Terrain
        T:ResetMaterialSlot(2)
        T:SetMaterialSlot(23, Enum.Material.Sand, "", Color3.new(1, 0, 0))
        task.wait(0.5)
        T:ResetMaterialSlot(23)
        T:SetMaterialSlot(24, Enum.Material.Rock, "", Color3.new(0, 1, 0))
        task.wait(0.5)
        print("server", T:GetMaterialSlot(25))
        "#,
    );
    add_local_script(
        &server,
        "Slots",
        r#"
        local T = workspace.Terrain
        print("joined", select('#', T:GetMaterialSlot(2)), T:GetMaterialSlot(23))
        T:SetMaterialSlot(25, Enum.Material.Snow, "", Color3.new(0, 0, 1))
        task.wait(0.7)
        print("later", select('#', T:GetMaterialSlot(23)), T:GetMaterialSlot(24))
        "#,
    );
    server.start();
    server.run_for(0.1);
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(1.2);
    assert_eq!(
        lines(session.client(0).unwrap()),
        [
            "joined 0 Enum.Material.Sand  1, 0, 0",
            "later 0 Enum.Material.Rock  0, 1, 0",
        ]
    );
    assert_eq!(lines(session.server()), ["server"]);
}
