//! MaterialService and MaterialVariant (`docs/behavior/rendering/materials.md`,
//! BE-215): identity and scriptability, variant lookup by name and base
//! material, overrides, missing assets, removal, invalid input and separate
//! DataModels.

use crate::tests::*;
use rook_types::Value;

#[test]
fn material_service_identity_and_overrides() {
    expect(
        r#"
        local ms = game:GetService("MaterialService")
        print("identity", ms.ClassName, ms == game.MaterialService, ms:IsA("MaterialService"), ms:IsA("Instance"))
        print("plastic", ms:GetBaseMaterialOverride(Enum.Material.Plastic))
        print("wood", ms:GetBaseMaterialOverride(Enum.Material.Wood))
        print("by name", ms:GetBaseMaterialOverride("Wood"))
        local before = ms:GetBaseMaterialOverride(Enum.Material.Wood)
        ms:SetBaseMaterialOverride(Enum.Material.Wood, "NoSuchVariant")
        print("any name", ms:GetBaseMaterialOverride(Enum.Material.Wood))
        ms:SetBaseMaterialOverride(Enum.Material.Wood, "")
        print("empty", string.format("%q", ms:GetBaseMaterialOverride(Enum.Material.Wood)))
        ms:SetBaseMaterialOverride(Enum.Material.Wood, before)
        print("restored", ms:GetBaseMaterialOverride(Enum.Material.Wood))
        print("unsupported",
            (pcall(function() return ms:GetBaseMaterialOverride(Enum.Material.Neon) end)),
            (pcall(function() return ms:SetBaseMaterialOverride(Enum.Material.Water, "x") end)))
        "#,
        0,
        &[
            "identity MaterialService true true true",
            "plastic Plastic",
            "wood Wood",
            "by name Wood",
            "any name NoSuchVariant",
            "empty \"\"",
            "restored Wood",
            "unsupported false false",
        ],
    );
}

#[test]
fn material_variant_lookup_follows_name_base_material_and_parent() {
    expect(
        r#"
        local ms = game:GetService("MaterialService")
        local folder = Instance.new("Folder")
        folder.Name = "Variants"
        folder.Parent = ms
        -- No texture maps: a variant whose assets are missing still looks up.
        local v = Instance.new("MaterialVariant")
        v.Name = "Mossy"
        v.Parent = folder
        print("defaults", v.BaseMaterial, v.StudsPerTile, v.MaterialPattern)
        print("found", ms:GetMaterialVariant(Enum.Material.Plastic, "Mossy") == v)
        print("other base", ms:GetMaterialVariant(Enum.Material.Brick, "Mossy"))
        print("missing", ms:GetMaterialVariant(Enum.Material.Plastic, "Nope"))
        print("empty name", ms:GetMaterialVariant(Enum.Material.Plastic, ""))
        v.Name = "Renamed"
        print("renamed", ms:GetMaterialVariant(Enum.Material.Plastic, "Mossy"), ms:GetMaterialVariant(Enum.Material.Plastic, "Renamed") == v)
        ms:SetBaseMaterialOverride(Enum.Material.Plastic, "Renamed")
        print("override", ms:GetBaseMaterialOverride(Enum.Material.Plastic))
        print("override finds", ms:GetMaterialVariant(Enum.Material.Plastic, ms:GetBaseMaterialOverride(Enum.Material.Plastic)) == v)
        v.Parent = nil
        print("removed", ms:GetMaterialVariant(Enum.Material.Plastic, "Renamed"))
        print("override stays", ms:GetBaseMaterialOverride(Enum.Material.Plastic))
        ms:SetBaseMaterialOverride(Enum.Material.Plastic, "")
        folder:Destroy()
        "#,
        0,
        &[
            "defaults Enum.Material.Plastic 10 Enum.MaterialPattern.Regular",
            "found true",
            "other base nil",
            "missing nil",
            "empty name nil",
            "renamed nil true",
            "override Renamed",
            "override finds true",
            "removed nil",
            "override stays Renamed",
        ],
    );
}

#[test]
fn material_service_invalid_input_and_denials() {
    expect(
        r#"
        local ms = game:GetService("MaterialService")
        local v = Instance.new("MaterialVariant")
        print("base read", v.BaseMaterial)
        print("base write", pcall(function() v.BaseMaterial = Enum.Material.Brick end))
        print("name property", pcall(function() return ms.PlasticName end))
        print("no material", pcall(function() return ms:GetBaseMaterialOverride() end))
        print("no name", pcall(function() return ms:GetMaterialVariant(Enum.Material.Plastic) end))
        print("wrong enum", pcall(function() return ms:GetBaseMaterialOverride(Enum.PartType.Ball) end))
        print("wrong name type", pcall(function() return ms:GetMaterialVariant(Enum.Material.Plastic, {}) end))
        print("bad item", pcall(function() return ms:GetBaseMaterialOverride(Enum.Material.Air) end))
        v:Destroy()
        "#,
        0,
        &[
            "base read Enum.Material.Plastic",
            "base write false The current thread cannot write 'BaseMaterial' (lacking capability Plugin)",
            "name property false PlasticName is not a valid member of MaterialService \"MaterialService\"",
            "no material false Argument 1 missing or nil",
            "no name false Argument 2 missing or nil",
            "wrong enum false Unable to cast PartType to Material",
            "wrong name type false invalid argument #2 to 'GetMaterialVariant' (string expected, got table)",
            "bad item false GetBaseMaterialOverride failed: Material 'Air' is not supported.",
        ],
    );
}

/// A variant's base material can't be set from a game script, so the test
/// changes it the way a place or plugin does, between two scripts.
#[test]
fn material_variant_lookup_follows_a_base_material_change() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let (service, variant) = {
        let dom = &mut rt.world_mut().dom;
        let service = dom.get_service("MaterialService").unwrap();
        let variant = dom.create_by_name("MaterialVariant").unwrap();
        dom.set_name(variant, "Mossy".to_owned()).unwrap();
        dom.set_parent(variant, Some(service)).unwrap();
        (service, variant)
    };
    let lookup = r#"
        local ms = game:GetService("MaterialService")
        print(ms:GetMaterialVariant(Enum.Material.Plastic, "Mossy"), ms:GetMaterialVariant(Enum.Material.Brick, "Mossy"))
    "#;
    rt.run_source("Workspace.Script", lookup, None).unwrap();
    let first = finish(&rt, 0);
    let brick = Value::Enum(rook_types::Material::Brick.value());
    rt.world_mut()
        .dom
        .set_property_by_name(variant, "BaseMaterial", brick)
        .unwrap();
    rt.run_source("Workspace.Script", lookup, None).unwrap();
    let second = finish(&rt, 0);
    assert_eq!(first, vec!["Mossy nil".to_owned()]);
    assert_eq!(second, vec!["nil Mossy".to_owned()]);
    assert_eq!(
        service,
        rt.world().dom.find_service("MaterialService").unwrap()
    );
}

/// Two DataModels have separate services and overrides.
#[test]
fn material_service_state_is_per_data_model() {
    let run = |set: &str| {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.run_source(
            "Workspace.Script",
            &format!(
                r#"
                local ms = game:GetService("MaterialService")
                {set}
                print(ms:GetBaseMaterialOverride(Enum.Material.Plastic))
                "#
            ),
            None,
        )
        .unwrap();
        finish(&rt, 0)
    };
    let set = r#"ms:SetBaseMaterialOverride(Enum.Material.Plastic, "OnlyHere")"#;
    assert_eq!(run(set), vec!["OnlyHere".to_owned()]);
    assert_eq!(run(""), vec!["Plastic".to_owned()]);
}
