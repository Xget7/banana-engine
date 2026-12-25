//! Scripts changing how the sky and lighting look reach the renderer.

use crate::tests::*;

/// Lighting's properties and its children's (a Sky arriving, changing or
/// leaving) mark the lighting as changed; instances elsewhere don't.
#[test]
fn sky_changes_mark_the_lighting() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.take_render_changes();
    let lighting = |s: &mut Server, source: &str| {
        s.run_extra_script(source).unwrap();
        let changes = s.take_render_changes();
        assert!(!changes.full, "{source}");
        changes.lighting
    };
    for source in [
        "game.Lighting.FogEnd = 500",
        "Instance.new('Sky').Parent = game.Lighting",
        "game.Lighting.Sky.SkyboxUp = 'rbxassetid://1'",
        "game.Lighting.Sky.Parent = nil",
    ] {
        assert!(lighting(&mut s, source), "{source}");
    }
    assert!(!lighting(
        &mut s,
        "Instance.new('Sky').Parent = game.ReplicatedStorage"
    ));
}

fn look(data_model: &DataModel) -> String {
    let world = data_model.runtime().world();
    let dom = &world.dom;
    let lighting = dom.find_service("Lighting").unwrap();
    let mut look = format!(
        "{} {} {:.4} {}",
        dom.enum_item_property(lighting, "LightingStyle").unwrap(),
        dom.bool_property(lighting, "PrioritizeLightingQuality")
            .unwrap(),
        dom.float_property(lighting, "Brightness").unwrap(),
        dom.float_property(lighting, "ExposureCompensation")
            .unwrap_or(0.0),
    );
    for &child in dom.children(lighting) {
        look += &format!(" {}", dom.name(child));
        if let Some(preset) = dom.enum_item_property(child, "TonemapperPreset") {
            look += &format!(":{preset}");
        }
    }
    look
}

#[test]
fn an_older_places_lighting_changes_once_as_in_studio() {
    let float = |name, value| format!(r#"<float name="{name}">{value}</float>"#);
    let token = |name, value| format!(r#"<token name="{name}">{value}</token>"#);
    let bright = |value| float("Brightness", value);
    let quality = |on| format!(r#"<bool name="PrioritizeLightingQuality">{on}</bool>"#);
    let marks =
        |encoded| format!(r#"<BinaryString name="AttributesSerialize">{encoded}</BinaryString>"#);
    let unified = marks("AQAAACYAAABSQlhfTGlnaHRpbmdUZWNobm9sb2d5VW5pZmllZE1pZ3JhdGlvbgMB");
    let effect = |class: &str, property: String| {
        format!(
            r#"<Item class="{class}" referent="E"><Properties><string name="Name">Mine</string>{property}</Properties></Item>"#
        )
    };
    for (properties, children, expected) in [
        (
            bright(2.0),
            String::new(),
            "Soft false 3.1334 0 ColorGrading:Retro Bloom",
        ),
        (
            bright(1.0) + &float("ExposureCompensation", 1.0),
            String::new(),
            "Soft false 1.9812 0 ColorGrading:Retro Bloom",
        ),
        (
            bright(2.0) + &token("Technology", 2) + &token("LightingStyle", 0),
            String::new(),
            "Soft false 3.1334 0 ColorGrading:Retro Bloom",
        ),
        (
            bright(2.0),
            effect("ColorGradingEffect", token("TonemapperPreset", 0)),
            "Soft false 3.1334 0 Mine:Retro Bloom",
        ),
        (
            bright(2.0),
            effect("BloomEffect", float("Intensity", 0.4)),
            "Soft false 3.1334 0 Mine ColorGrading:Retro",
        ),
        (
            bright(1.0) + &unified + &token("LightingStyle", 0) + &quality(false),
            String::new(),
            "Realistic false 1.9812 0 ColorGrading:Retro Bloom",
        ),
        (
            bright(2.0)
                + &unified
                + &token("Technology", 1)
                + &token("LightingStyle", 1)
                + &quality(true),
            String::new(),
            "Soft true 2.0000 0",
        ),
        (
            bright(2.0) + &token("Technology", 1),
            String::new(),
            "Soft false 2.0000 0",
        ),
        (
            bright(2.0) + &token("Technology", 3),
            String::new(),
            "Soft true 2.0000 0",
        ),
        (
            bright(2.0) + &token("Technology", 4) + &token("LightingStyle", 1),
            String::new(),
            "Realistic true 2.0000 0",
        ),
        (
            bright(3.0) + &token("LightingStyle", 0) + &quality(true),
            String::new(),
            "Realistic true 3.0000 0",
        ),
    ] {
        let place = format!(
            r#"<roblox version="4"><Item class="Lighting" referent="L"><Properties><string name="Name">Lighting</string>{properties}</Properties>{children}</Item></roblox>"#
        );
        let opened = DataModel::load_place(place.as_bytes(), &Options::default()).unwrap();
        assert_eq!(look(&opened), expected, "{properties}");

        let world = opened.runtime().world();
        let weak = rook_formats::from_dom(&world.dom, world.dom.children(world.dom.root()));
        let again = rook_formats::save(&weak, rook_formats::Format::Binary).unwrap();
        let again = DataModel::load_place(&again, &Options::default()).unwrap();
        assert_eq!(
            look(&again),
            expected,
            "saved and opened again: {properties}"
        );
    }
}
