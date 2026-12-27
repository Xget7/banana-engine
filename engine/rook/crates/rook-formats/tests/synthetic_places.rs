//! Synthetic place round trips across both file formats and the runtime DOM.
//!
//! The trees are built in code, so every property is chosen by the test and no
//! private place is needed. The ignored `write_studio_fixture` test writes the
//! same place to `out/be011/` for independent Studio verification.

#![expect(
    clippy::disallowed_methods,
    reason = "the ignored fixture test writes files on the machine running the tests"
)]

use std::path::Path;

use rbx_dom_weak::{InstanceBuilder, WeakDom};
use rbx_types::{
    Attributes, Axes, BinaryString, BrickColor, CFrame, Color3, Color3uint8, ColorSequence,
    ColorSequenceKeypoint, Content, ContentId, CustomPhysicalProperties, Enum, EnumItem, Faces,
    Font, FontStyle, FontWeight, MaterialColors, Matrix3, NetAssetRef, NumberRange, NumberSequence,
    NumberSequenceKeypoint, PhysicalProperties, Ray, Rect, SecurityCapabilities, SharedString,
    Tags, TerrainMaterials, UDim, UDim2, UniqueId, Variant, Vector2, Vector3, Vector3int16,
};
use rook_formats::{
    CompareOptions, Difference, Format, SaveError, compare, compare_with, copy_into_dom, from_dom,
    load, save, save_with_report,
};

fn enum_value(name: &str, item: &str) -> Enum {
    let db = rook_reflection::database();
    let kind = db.enum_by_name(name).expect("enum exists");
    Enum::from_u32(kind.item_value(item).expect("enum item exists"))
}

/// A 32^3 Grass chunk at the origin, written as Studio writes smooth terrain:
/// version 1, chunk size 2^5, offset 0, then 128 runs of 256 full voxels.
fn smooth_grid() -> BinaryString {
    let mut bytes = vec![1, 5];
    bytes.extend_from_slice(&[0; 12]);
    for _ in 0..128 {
        bytes.extend_from_slice(&[0x82, 255]);
    }
    BinaryString::from(bytes)
}

const SERVER_SOURCE: &str = "\r\nlocal module = {}\r\nlocal text = 'hi <&> ]]> \u{263a} \u{1F600}'\r\nprint(text)\r\nreturn module\r\n";
const CLIENT_SOURCE: &str = "print('client')\n";
const MODULE_SOURCE: &str = "  local M = {}\n  function M.answer() return 42 end\n  return M  ";
const SPECIAL_TEXT: &str = "Hello <&> ]]> \r\n line\tend\u{263a}\u{1F600}";

fn attributes() -> Attributes {
    Attributes::new()
        .with("Bool", true)
        .with("Int", 7i32)
        .with("Float", 1.5f32)
        .with("Double", 2.25f64)
        .with("Greeting", "hello \u{263a}")
        .with("Binary", BinaryString::from(vec![0u8, 1, 2, 255]))
        .with("Vector2", Vector2::new(1.0, 2.0))
        .with("Vector3", Vector3::new(3.0, 4.0, 5.0))
        .with("Color", Color3::new(0.5, 0.25, 0.75))
        .with("Brick", BrickColor::from_number(194).unwrap())
        .with("CFrame", CFrame::identity())
        .with(
            "Enum",
            EnumItem {
                ty: "Material".into(),
                value: 256,
            },
        )
        .with(
            "Font",
            Font::new(
                "rbxasset://fonts/families/SourceSansPro.json",
                FontWeight::Bold,
                FontStyle::Italic,
            ),
        )
        .with("UDim", UDim::new(0.5, 12))
        .with("UDim2", UDim2::new(UDim::new(0.5, 1), UDim::new(0.25, 2)))
        .with("Range", NumberRange::new(1.0, 2.0))
        .with(
            "Sequence",
            NumberSequence {
                keypoints: vec![
                    NumberSequenceKeypoint::new(0.0, 1.0, 0.0),
                    NumberSequenceKeypoint::new(1.0, 2.0, 0.5),
                ],
            },
        )
        .with(
            "Colors",
            ColorSequence {
                keypoints: vec![
                    ColorSequenceKeypoint::new(0.0, Color3::new(1.0, 0.0, 0.0)),
                    ColorSequenceKeypoint::new(1.0, Color3::new(0.0, 0.0, 1.0)),
                ],
            },
        )
        .with(
            "Rect",
            Rect::new(Vector2::new(0.0, 1.0), Vector2::new(2.0, 3.0)),
        )
}

fn unknown_gadget(target: rbx_types::Ref) -> InstanceBuilder {
    InstanceBuilder::new("FutureGadget")
        .with_name("Unknown")
        .with_property("RefProp", target)
        .with_property("BinaryProp", BinaryString::from(vec![1u8, 2, 3]))
        .with_property("Int32Prop", 12i32)
        .with_property("Int64Prop", 34i64)
        .with_property("Float32Prop", 1.5f32)
        .with_property("Float64Prop", 2.5f64)
        .with_property("BoolProp", true)
        .with_property("Vector2Prop", Vector2::new(1.0, 2.0))
        .with_property("Vector3Prop", Vector3::new(1.0, 2.0, 3.0))
        .with_property(
            "CFrameProp",
            CFrame::new(Vector3::new(1.0, 2.0, 3.0), Matrix3::identity()),
        )
        .with_property("Color3Prop", Color3::new(0.25, 0.5, 0.75))
        .with_property("EnumProp", Enum::from_u32(5))
        .with_property("SharedProp", SharedString::new(b"shared-unknown".to_vec()))
        .with_property("ContentProp", Content::from_uri("rbxassetid://1"))
        .with_property("UniqueIdProp", UniqueId::new(7, 8, 9))
        .with_property("SecurityProp", SecurityCapabilities::from_bits(3))
        .with_property("UDimProp", UDim::new(0.5, 3))
        .with_property(
            "UDim2Prop",
            UDim2::new(UDim::new(0.5, 3), UDim::new(0.25, 4)),
        )
        .with_property(
            "Attributes",
            Attributes::new().with("Flag", true).with("Count", 3i32),
        )
        .with_property("Tags", Tags::from(vec!["Mystery".to_owned()]))
}

/// A synthetic place with hierarchy, references (including a forward one),
/// attributes, scripts, terrain, shared strings, modern types and an unknown
/// class, using values both formats preserve exactly.
pub fn synthetic_place() -> WeakDom {
    synthetic_place_with_unknown(true)
}

fn core_place() -> WeakDom {
    synthetic_place_with_unknown(false)
}

fn synthetic_place_with_unknown(include_unknown: bool) -> WeakDom {
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let ws = dom.insert(
        dom.root_ref(),
        InstanceBuilder::new("Workspace").with_name("Workspace"),
    );

    let brick_builder = InstanceBuilder::new("Part")
        .with_name("Brick")
        .with_property("Size", Vector3::new(4.0, 1.2, 2.0))
        .with_property("Anchored", true)
        .with_property(
            "CFrame",
            CFrame::new(
                Vector3::new(1.5, 2.25, -3.75),
                Matrix3::new(
                    Vector3::new(0.6, 0.8, 0.0),
                    Vector3::new(-0.8, 0.6, 0.0),
                    Vector3::new(0.0, 0.0, 1.0),
                ),
            ),
        )
        .with_property(
            "Color",
            Color3::new(51.0 / 255.0, 102.0 / 255.0, 153.0 / 255.0),
        )
        .with_property("Material", enum_value("Material", "Wood"))
        .with_property("Shape", enum_value("PartType", "Block"))
        .with_property(
            "CustomPhysicalProperties",
            PhysicalProperties::Custom(CustomPhysicalProperties::new(
                2.0, 0.5, 0.3, 1.0, 1.0, 0.25,
            )),
        )
        .with_property("Transparency", 0.25f32)
        .with_property("UniqueId", UniqueId::new(1, 2, 3))
        .with_property("HistoryId", UniqueId::new(4, 5, 6))
        .with_property("Capabilities", SecurityCapabilities::from_bits(0x1234_5678))
        .with_property("SourceAssetId", 42i64)
        .with_property("Attributes", attributes())
        .with_property(
            "Tags",
            Tags::from(vec!["Alpha".to_owned(), "Beta".to_owned()]),
        );
    let brick_ref = brick_builder.referent();
    dom.insert(ws, brick_builder);

    dom.insert(
        ws,
        InstanceBuilder::new("ObjectValue")
            .with_name("Backward")
            .with_property("Value", brick_ref),
    );
    let future_builder = InstanceBuilder::new("Camera")
        .with_name("ForwardTarget")
        .with_property("CFrame", CFrame::identity());
    let future_ref = future_builder.referent();
    dom.insert(
        ws,
        InstanceBuilder::new("ObjectValue")
            .with_name("Forward")
            .with_property("Value", future_ref),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("StringValue")
            .with_name("Text")
            .with_property("Value", SPECIAL_TEXT.to_owned()),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("Script")
            .with_name("ServerMain")
            .with_property("Source", SERVER_SOURCE.to_owned())
            .with_property("SourceAssetId", 999i64)
            .with_property("Capabilities", SecurityCapabilities::from_bits(1)),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("LocalScript")
            .with_name("ClientMain")
            .with_property("Source", CLIENT_SOURCE.to_owned())
            .with_property("LinkedSource", ContentId::from("rbxassetid://123")),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("ModuleScript")
            .with_name("Shared")
            .with_property("Source", MODULE_SOURCE.to_owned()),
    );
    dom.insert(ws, future_builder);

    let mut material_colors = MaterialColors::new();
    material_colors.set_color(TerrainMaterials::Grass, Color3uint8::new(10, 20, 30));
    material_colors.set_color(TerrainMaterials::Rock, Color3uint8::new(40, 50, 60));
    let shared = SharedString::new(b"terrain shared materials bytes".to_vec());
    dom.insert(
        ws,
        InstanceBuilder::new("Terrain")
            .with_name("Terrain")
            .with_property("SmoothGrid", smooth_grid())
            .with_property("PhysicsGrid", BinaryString::from(vec![1u8, 2, 3, 4]))
            .with_property("Materials", shared.clone())
            .with_property("MaterialColors", material_colors)
            .with_property("WaterColor", Color3::new(0.1, 0.5, 0.75))
            .with_property("WaterTransparency", 0.1f32)
            .with_property("WaterWaveSize", 0.2f32)
            .with_property("WaterWaveSpeed", 10.0f32)
            .with_property("WaterReflectance", 0.9f32)
            .with_property("Decoration", true),
    );

    let model = InstanceBuilder::new("Model")
        .with_name("Kit")
        .with_property(
            "WorldPivotData",
            Some(CFrame::new(
                Vector3::new(10.0, 20.0, 30.0),
                Matrix3::identity(),
            )),
        )
        .with_property("PrimaryPart", brick_ref)
        .with_property("ModelMeshData", shared)
        .with_property(
            "SlimHash",
            SharedString::new((0u8..=255).collect::<Vec<_>>()),
        )
        .with_child(
            InstanceBuilder::new("TextLabel")
                .with_name("Caption")
                .with_property(
                    "FontFace",
                    Font {
                        family: "rbxasset://fonts/families/SourceSansPro.json".into(),
                        weight: FontWeight::SemiBold,
                        style: FontStyle::Italic,
                        cached_face_id: Some(
                            "rbxasset://fonts/SourceSansPro-SemiBoldItalic.ttf".into(),
                        ),
                    },
                )
                .with_property("Size", UDim2::new(UDim::new(0.5, 10), UDim::new(0.25, -5)))
                .with_property("TextColor3", Color3::new(0.25, 0.5, 0.75))
                .with_property("TextSize", 18.0f32)
                .with_property("Visible", true),
        )
        .with_child(
            InstanceBuilder::new("ImageLabel")
                .with_name("Icon")
                .with_property("ImageContent", Content::from_uri("rbxassetid://456"))
                .with_property(
                    "SliceCenter",
                    Rect::new(Vector2::new(1.0, 2.0), Vector2::new(3.0, 4.0)),
                )
                .with_property("ImageRectSize", Vector2::new(16.0, 32.0))
                .with_property("Size", UDim2::new(UDim::new(0.25, 0), UDim::new(0.25, 0))),
        )
        .with_child(
            InstanceBuilder::new("AudioPlayer")
                .with_name("Player")
                .with_property("PlaybackSpeed", 1.25f64)
                .with_property("TimePosition", 3.5f64)
                .with_property("PlaybackRegion", NumberRange::new(0.5, 30.25))
                .with_property("AudioContent", Content::from_uri("rbxassetid://789")),
        )
        .with_child(
            InstanceBuilder::new("ParticleEmitter")
                .with_name("Motes")
                .with_property(
                    "Color",
                    ColorSequence {
                        keypoints: vec![
                            ColorSequenceKeypoint::new(0.0, Color3::new(1.0, 0.0, 0.0)),
                            ColorSequenceKeypoint::new(1.0, Color3::new(0.0, 0.0, 1.0)),
                        ],
                    },
                )
                .with_property(
                    "Size",
                    NumberSequence {
                        keypoints: vec![
                            NumberSequenceKeypoint::new(0.0, 0.5, 0.0),
                            NumberSequenceKeypoint::new(1.0, 1.5, 0.25),
                        ],
                    },
                )
                .with_property(
                    "Transparency",
                    NumberSequence {
                        keypoints: vec![
                            NumberSequenceKeypoint::new(0.0, 0.0, 0.0),
                            NumberSequenceKeypoint::new(1.0, 1.0, 0.0),
                        ],
                    },
                )
                .with_property(
                    "TextureContent",
                    Content::from_uri("rbxasset://textures/sparkle.png"),
                ),
        )
        .with_child(
            InstanceBuilder::new("NumberValue")
                .with_name("Double")
                .with_property("Value", 1.234_567_890_123_45f64),
        )
        .with_child(
            InstanceBuilder::new("BrickColorValue")
                .with_name("BrickTone")
                .with_property("Value", BrickColor::from_number(194).unwrap()),
        )
        .with_child(
            InstanceBuilder::new("RayValue")
                .with_name("Ray")
                .with_property(
                    "Value",
                    Ray::new(Vector3::new(1.0, 2.0, 3.0), Vector3::new(0.0, 1.0, 0.0)),
                ),
        )
        .with_child(
            InstanceBuilder::new("ArcHandles")
                .with_name("Arcs")
                .with_property("Axes", Axes::X)
                .with_property("Color3", Color3::new(1.0, 0.0, 0.0)),
        )
        .with_child(
            InstanceBuilder::new("Handles")
                .with_name("Faces")
                .with_property("Faces", Faces::TOP)
                .with_property("Color3", Color3::new(0.0, 1.0, 0.0)),
        )
        .with_child(
            InstanceBuilder::new("TerrainRegion")
                .with_name("Region")
                .with_property("ExtentsMin", Vector3int16::new(-1, -2, -3))
                .with_property("ExtentsMax", Vector3int16::new(4, 5, 6))
                .with_property("SmoothGrid", BinaryString::from(vec![1u8, 5])),
        )
        .with_child(
            InstanceBuilder::new("PartOperation")
                .with_name("Union")
                .with_property("SolidMeshHolder", NetAssetRef::new(vec![7, 7, 7]))
                .with_property("MeshData2", SharedString::new(vec![5, 6, 7])),
        )
        .with_child(
            InstanceBuilder::new("Folder")
                .with_name("EmptyAttributes")
                .with_property("Attributes", Attributes::new()),
        );
    dom.insert(ws, model);

    if include_unknown {
        dom.insert(ws, unknown_gadget(brick_ref));
    }
    dom
}

/// A small place whose only non-service class is unknown to the reflection
/// database, for checking how a host handles one.
fn unknown_place() -> WeakDom {
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let ws = dom.insert(
        dom.root_ref(),
        InstanceBuilder::new("Workspace").with_name("Workspace"),
    );
    let target = dom.insert(
        ws,
        InstanceBuilder::new("Part")
            .with_name("Target")
            .with_property("Anchored", true),
    );
    dom.insert(ws, unknown_gadget(target));
    dom
}

fn diffs(dom: &WeakDom, format: Format) -> Vec<Difference> {
    let bytes = save(dom, format).unwrap_or_else(|e| panic!("{format:?} save: {e}"));
    let loaded = load(&bytes).unwrap_or_else(|e| panic!("{format:?} load: {e}"));
    assert_eq!(loaded.format, format);
    compare(dom, &loaded.dom)
}

fn changed_properties(diffs: &[Difference]) -> Vec<(String, String)> {
    diffs
        .iter()
        .filter_map(|d| match d {
            Difference::PropertyChanged {
                property, from, to, ..
            } => Some((property.clone(), format!("{from} -> {to}"))),
            _ => None,
        })
        .collect()
}

#[test]
fn synthetic_place_round_trips_in_both_formats() {
    let dom = synthetic_place();
    for format in [Format::Binary, Format::Xml] {
        let first = save(&dom, format).unwrap();
        let loaded = load(&first).unwrap();
        assert_eq!(loaded.format, format);
        let diffs = compare(&dom, &loaded.dom);
        assert!(diffs.is_empty(), "{format:?}: {diffs:#?}");

        let again = save(&loaded.dom, format).unwrap();
        assert_eq!(first, again, "{format:?} output is deterministic");
        match format {
            Format::Binary => assert!(
                first.windows(4).any(|window| window == b"SSTR"),
                "binary writes its shared string table"
            ),
            Format::Xml => {
                let xml = String::from_utf8_lossy(&first);
                assert_eq!(
                    xml.matches("<SharedString md5=").count(),
                    5,
                    "XML writes each shared string and NetAssetRef once"
                );
            }
        }

        let sources: Vec<&str> = loaded.script_sources().collect();
        for source in [SERVER_SOURCE, CLIENT_SOURCE, MODULE_SOURCE] {
            assert!(
                sources.contains(&source),
                "{format:?} script source changed: {sources:#?}"
            );
        }
        let terrain = loaded
            .dom
            .descendants()
            .find(|i| i.class == "Terrain")
            .expect("terrain survives");
        assert_eq!(
            terrain.properties.get(&"SmoothGrid".into()),
            Some(&rbx_types::Variant::BinaryString(smooth_grid()))
        );
    }
}

#[test]
fn runtime_dom_round_trip_keeps_the_synthetic_place() {
    let dom = synthetic_place();
    for format in [Format::Binary, Format::Xml] {
        let bytes = save(&dom, format).unwrap();
        let loaded = load(&bytes).unwrap();

        let mut runtime = rook_dom::Dom::new();
        let root = runtime.root();
        let converted = copy_into_dom(&loaded.dom, &mut runtime, root);
        assert!(!converted.duplicate_unique_ids);
        let back = from_dom(&runtime, &converted.top);
        let diffs = compare(&loaded.dom, &back);
        assert!(diffs.is_empty(), "{format:?}: {diffs:#?}");

        let resaved = save(&back, format).unwrap();
        let reloaded = load(&resaved).unwrap();
        let diffs = compare_with(
            &loaded.dom,
            &reloaded.dom,
            CompareOptions {
                float_tolerance: Some(1e-5),
            },
        );
        assert!(diffs.is_empty(), "{format:?}: {diffs:#?}");
    }
}

#[test]
fn xml_carriage_returns_round_trip() {
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let ws = dom.insert(
        dom.root_ref(),
        InstanceBuilder::new("Workspace").with_name("Workspace"),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("StringValue")
            .with_name("Lines")
            .with_property("Value", "first\r\nsecond\rthird".to_owned()),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("Script")
            .with_name("Lines")
            .with_property("Source", "\r\nprint('x')\r\nreturn 1\r\n".to_owned()),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("ImageLabel")
            .with_name("With\rName")
            .with_property("ImageContent", Content::from_uri("rbxasset://a\rb")),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("LocalScript")
            .with_name("Linked")
            .with_property("LinkedSource", ContentId::from("rbxassetid://1\r2"))
            .with_property("Source", "return nil\n".to_owned()),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("TextLabel")
            .with_name("Font")
            .with_property(
                "FontFace",
                Font {
                    family: "rbxasset://f\r.json".into(),
                    weight: FontWeight::Regular,
                    style: FontStyle::Normal,
                    cached_face_id: Some("rbxasset://c\r.ttf".into()),
                },
            ),
    );
    let bytes = save(&dom, Format::Xml).unwrap();
    assert!(
        bytes.windows(5).any(|w| w == b"&#13;"),
        "carriage returns are escaped in XML text"
    );
    let loaded = load(&bytes).unwrap();
    let diffs = compare(&dom, &loaded.dom);
    assert!(diffs.is_empty(), "{diffs:#?}");
    assert_eq!(
        loaded.script_sources().collect::<Vec<_>>(),
        ["\r\nprint('x')\r\nreturn 1\r\n", "return nil\n"]
    );
}

#[test]
fn unknown_class_attributes_tags_and_references_round_trip() {
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let ws = dom.insert(
        dom.root_ref(),
        InstanceBuilder::new("Workspace").with_name("Workspace"),
    );
    let part = dom.insert(
        ws,
        InstanceBuilder::new("Part")
            .with_name("Target")
            .with_property("Anchored", true),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("FutureGadget")
            .with_name("Unknown")
            .with_property("Target", part)
            .with_property(
                "Attributes",
                Attributes::new().with("Flag", true).with("Label", "text"),
            )
            .with_property("Tags", Tags::from(vec!["One".to_owned(), "Two".to_owned()])),
    );
    for format in [Format::Binary, Format::Xml] {
        let bytes = save(&dom, format).unwrap();
        let loaded = load(&bytes).unwrap();
        let diffs = compare(&dom, &loaded.dom);
        assert!(diffs.is_empty(), "{format:?}: {diffs:#?}");
        let unknown = loaded
            .dom
            .descendants()
            .find(|i| i.class == "FutureGadget")
            .expect("unknown class survives");
        assert!(matches!(
            unknown.properties.get(&"Attributes".into()),
            Some(rbx_types::Variant::Attributes(_))
        ));
        assert!(matches!(
            unknown.properties.get(&"Tags".into()),
            Some(rbx_types::Variant::Tags(_))
        ));
    }
}

#[test]
fn unknown_class_serialized_attributes_and_tags_are_parsed_on_load() {
    let attrs = Attributes::new().with("Flag", true).with("Count", 3i32);
    let mut blob = Vec::new();
    attrs.to_writer(&mut blob).unwrap();
    let tags = Tags::from(vec!["Mystery".to_owned()]);
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let ws = dom.insert(
        dom.root_ref(),
        InstanceBuilder::new("Workspace").with_name("Workspace"),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("FutureGadget")
            .with_name("Unknown")
            .with_property("AttributesSerialize", BinaryString::from(blob))
            .with_property("Tags", BinaryString::from(tags.encode())),
    );
    for format in [Format::Binary, Format::Xml] {
        let bytes = save(&dom, format).unwrap();
        let loaded = load(&bytes).unwrap();
        let unknown = loaded
            .dom
            .descendants()
            .find(|i| i.class == "FutureGadget")
            .expect("unknown class survives");
        assert_eq!(
            unknown.properties.get(&"Attributes".into()),
            Some(&rbx_types::Variant::Attributes(attrs.clone())),
            "{format:?}"
        );
        assert_eq!(
            unknown.properties.get(&"Tags".into()),
            Some(&rbx_types::Variant::Tags(tags.clone())),
            "{format:?}"
        );
        assert!(
            !unknown
                .properties
                .contains_key(&"AttributesSerialize".into()),
            "{format:?}"
        );
    }
}

#[test]
fn unknown_class_shared_string_tags_parse_on_binary_load() {
    let tags = Tags::from(vec!["Mystery".to_owned(), "Second".to_owned()]);
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let ws = dom.insert(
        dom.root_ref(),
        InstanceBuilder::new("Workspace").with_name("Workspace"),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("FutureGadget")
            .with_name("Unknown")
            .with_property("Tags", SharedString::new(tags.encode())),
    );
    let bytes = save(&dom, Format::Binary).unwrap();
    assert!(bytes.windows(4).any(|window| window == b"SSTR"));
    let loaded = load(&bytes).unwrap();
    let unknown = loaded
        .dom
        .descendants()
        .find(|i| i.class == "FutureGadget")
        .expect("unknown class survives");
    assert_eq!(
        unknown.properties.get(&"Tags".into()),
        Some(&rbx_types::Variant::Tags(tags))
    );
    let resaved = save(&loaded.dom, Format::Binary).unwrap();
    let reloaded = load(&resaved).unwrap();
    let diffs = compare(&loaded.dom, &reloaded.dom);
    assert!(diffs.is_empty(), "{diffs:#?}");
}

#[test]
fn xml_numeric_pua_and_carriage_return_references_round_trip() {
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let ws = dom.insert(
        dom.root_ref(),
        InstanceBuilder::new("Workspace").with_name("Workspace"),
    );
    let text = "first\r\u{E000}second\u{E001}\r\nthird";
    let source = "print('\u{E000}')\r\nreturn 1";
    dom.insert(
        ws,
        InstanceBuilder::new("StringValue")
            .with_name("Text")
            .with_property("Value", text.to_owned()),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("Script")
            .with_name("Source")
            .with_property("Source", source.to_owned()),
    );
    let saved = save(&dom, Format::Xml).unwrap();
    let xml = String::from_utf8(saved)
        .unwrap()
        .replace('\u{E000}', "&#xE000;")
        .replace('\u{E001}', "&#57345;");
    assert!(xml.contains("&#xE000;"));
    assert!(xml.contains("&#57345;"));
    assert!(xml.contains("&#13;"));
    let loaded = load(xml.as_bytes()).unwrap();
    let diffs = compare(&dom, &loaded.dom);
    assert!(diffs.is_empty(), "{diffs:#?}");
    assert_eq!(loaded.script_sources().collect::<Vec<_>>(), [source]);
}

#[test]
fn content_object_references_round_trip_in_binary_and_xml_reports_them() {
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let ws = dom.insert(
        dom.root_ref(),
        InstanceBuilder::new("Workspace").with_name("Workspace"),
    );
    let target = dom.insert(
        ws,
        InstanceBuilder::new("Part")
            .with_name("Target")
            .with_property("Anchored", true),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("ImageLabel")
            .with_name("Label")
            .with_property("ImageContent", Content::from_referent(target)),
    );
    let bytes = save(&dom, Format::Binary).unwrap();
    let loaded = load(&bytes).unwrap();
    let diffs = compare(&dom, &loaded.dom);
    assert!(diffs.is_empty(), "{diffs:#?}");
    let label = loaded
        .dom
        .descendants()
        .find(|i| i.class == "ImageLabel")
        .unwrap();
    let content = match label.properties.get(&"ImageContent".into()) {
        Some(rbx_types::Variant::Content(content)) => content,
        other => panic!("ImageContent: {other:?}"),
    };
    let target = loaded
        .dom
        .descendants()
        .find(|i| i.class == "Part")
        .unwrap();
    assert_eq!(content.as_object(), Some(target.referent()));

    let error = save(&dom, Format::Xml).unwrap_err();
    assert!(
        matches!(error, SaveError::Xml(_)),
        "XML reports unsupported Content object references: {error:?}"
    );
}

#[test]
fn content_object_references_map_through_the_runtime_dom() {
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let ws = dom.insert(
        dom.root_ref(),
        InstanceBuilder::new("Workspace").with_name("Workspace"),
    );
    let target = dom.insert(
        ws,
        InstanceBuilder::new("Part")
            .with_name("Target")
            .with_property("Anchored", true),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("ImageLabel")
            .with_name("Label")
            .with_property("ImageContent", Content::from_referent(target)),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("FutureGadget")
            .with_name("Unknown")
            .with_property("ContentProp", Content::from_referent(target)),
    );
    let bytes = save(&dom, Format::Binary).unwrap();
    let loaded = load(&bytes).unwrap();

    let mut runtime = rook_dom::Dom::new();
    let root = runtime.root();
    let converted = copy_into_dom(&loaded.dom, &mut runtime, root);
    let workspace = runtime.find_service("Workspace").unwrap();
    let target_id = runtime
        .find_first_child(workspace, "Target", false)
        .unwrap();
    let label = runtime.find_first_child(workspace, "Label", false).unwrap();
    assert_eq!(
        runtime.content_object_property(label, "ImageContent"),
        Some(target_id)
    );
    let back = from_dom(&runtime, &converted.top);
    let diffs = compare(&loaded.dom, &back);
    assert!(diffs.is_empty(), "{diffs:#?}");

    let mut source = rook_dom::Dom::new();
    let root = source.root();
    let target = source.create_by_name("Part").unwrap();
    source.set_name(target, "Target".to_owned()).unwrap();
    source.set_parent(target, Some(root)).unwrap();
    let label = source.create_by_name("ImageLabel").unwrap();
    source.set_name(label, "Label".to_owned()).unwrap();
    source.set_parent(label, Some(root)).unwrap();
    source
        .set_property_by_name(
            label,
            "ImageContent",
            rook_types::Value::Content(Content::from_referent(rook_dom::object_ref(target))),
        )
        .unwrap();
    let exported = from_dom(&source, &[target, label]);
    let image = exported
        .descendants()
        .find(|i| i.class == "ImageLabel")
        .unwrap();
    let exported_target = exported.descendants().find(|i| i.class == "Part").unwrap();
    let content = match image.properties.get(&"ImageContent".into()) {
        Some(rbx_types::Variant::Content(content)) => content,
        other => panic!("ImageContent: {other:?}"),
    };
    assert_eq!(content.as_object(), Some(exported_target.referent()));

    let saved = save(&exported, Format::Binary).unwrap();
    let reloaded = load(&saved).unwrap();
    let diffs = compare(&exported, &reloaded.dom);
    assert!(diffs.is_empty(), "{diffs:#?}");
    let image = reloaded
        .dom
        .descendants()
        .find(|i| i.class == "ImageLabel")
        .unwrap();
    let reloaded_target = reloaded
        .dom
        .descendants()
        .find(|i| i.class == "Part")
        .unwrap();
    let content = match image.properties.get(&"ImageContent".into()) {
        Some(rbx_types::Variant::Content(content)) => content,
        other => panic!("ImageContent: {other:?}"),
    };
    assert_eq!(content.as_object(), Some(reloaded_target.referent()));
}

#[test]
fn bytes_held_for_a_shared_string_property_save_in_both_formats() {
    let union = InstanceBuilder::new("UnionOperation")
        .with_property("PhysicalConfigData", BinaryString::from(vec![3u8, 0, 255]));
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(union));
    for format in [Format::Binary, Format::Xml] {
        let bytes = save(&dom, format).unwrap_or_else(|e| panic!("{format:?} save: {e}"));
        let loaded = load(&bytes).unwrap_or_else(|e| panic!("{format:?} load: {e}"));
        let union = loaded.dom.root().children()[0];
        let union = loaded.dom.get_by_ref(union).unwrap();
        assert_eq!(
            union.properties.get(&"PhysicalConfigData".into()),
            Some(&Variant::SharedString(SharedString::new(vec![3, 0, 255]))),
            "{format:?}"
        );
    }
}

#[test]
fn lossy_conversions_are_reported() {
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let ws = dom.insert(
        dom.root_ref(),
        InstanceBuilder::new("Workspace").with_name("Workspace"),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("Part")
            .with_name("Quantized")
            .with_property("Color", Color3::new(0.1, 0.2, 0.3)),
    );
    let missing = InstanceBuilder::new("Part").with_name("Missing").referent();
    dom.insert(
        ws,
        InstanceBuilder::new("ObjectValue")
            .with_name("Dangling")
            .with_property("Value", missing),
    );
    dom.insert(
        ws,
        InstanceBuilder::new("FutureGadget")
            .with_name("Lossy")
            .with_property("StringProp", "abc".to_owned())
            .with_property("BrickColorProp", BrickColor::from_number(194).unwrap())
            .with_property("AttrsProp", Attributes::new().with("X", 1i32))
            .with_property("TagsProp", Tags::from(vec!["One".to_owned()]))
            .with_property("Ref", missing),
    );

    let binary = changed_properties(&diffs(&dom, Format::Binary));
    for property in [
        "Color",
        "Value",
        "StringProp",
        "AttrsProp",
        "TagsProp",
        "Ref",
    ] {
        assert!(
            binary.iter().any(|(name, _)| name == property),
            "binary reports {property}: {binary:#?}"
        );
    }
    assert!(
        !binary.iter().any(|(name, _)| name == "BrickColorProp"),
        "binary preserves BrickColor on unknown properties: {binary:#?}"
    );
    assert!(
        binary
            .iter()
            .any(|(name, change)| name == "StringProp" && change.contains("BinaryString")),
        "binary reports String as BinaryString: {binary:#?}"
    );

    let xml = changed_properties(&diffs(&dom, Format::Xml));
    for property in [
        "Color",
        "Value",
        "BrickColorProp",
        "AttrsProp",
        "TagsProp",
        "Ref",
    ] {
        assert!(
            xml.iter().any(|(name, _)| name == property),
            "XML reports {property}: {xml:#?}"
        );
    }
    assert!(
        !xml.iter().any(|(name, _)| name == "StringProp"),
        "XML preserves String on unknown properties: {xml:#?}"
    );
    assert!(
        xml.iter()
            .any(|(name, change)| name == "BrickColorProp" && change.contains("Int32")),
        "XML reports BrickColor as Int32: {xml:#?}"
    );
}

#[test]
#[ignore = "writes the Studio verification fixture under out/be011/"]
fn write_studio_fixture() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    let out = root.join("out/be011");
    std::fs::create_dir_all(&out).unwrap();
    for (name, dom) in [("synthetic", core_place()), ("unknown", unknown_place())] {
        std::fs::write(
            out.join(format!("{name}.rbxlx")),
            save(&dom, Format::Xml).unwrap(),
        )
        .unwrap();
        std::fs::write(
            out.join(format!("{name}.rbxl")),
            save(&dom, Format::Binary).unwrap(),
        )
        .unwrap();
    }
    eprintln!("wrote {}", out.display());
}

#[test]
fn xml_text_saves_in_one_piece_and_loads_whole() {
    let unchanged = |text| (text, text);
    for (text, read) in [
        unchanged("a\r\nb\r\n"),
        unchanged("-- ]]> <&>\nreturn 1\n"),
        ("a\u{0}b", "a\u{FFFD}b"),
        unchanged("\u{1}\u{8}\u{b}\u{c}\u{e}\u{10}\u{1f}"),
        unchanged("]]>\u{10}\r\n\t"),
        unchanged("\r\n"),
        unchanged("\n\n  a\n\n"),
        unchanged("\u{7f}\u{85}"),
        unchanged("a\u{fffe}\u{ffff}b"),
    ] {
        let dom = WeakDom::new(
            InstanceBuilder::new("DataModel")
                .with_child(
                    InstanceBuilder::new("StringValue")
                        .with_name(text)
                        .with_property("Value", text),
                )
                .with_child(InstanceBuilder::new("Script").with_property("Source", text)),
        );
        let report = save_with_report(&dom, Format::Xml).unwrap();
        assert_eq!(
            report.replaced.len(),
            if text == read { 0 } else { 3 },
            "{text:?}"
        );
        let binary = load(&save(&dom, Format::Binary).unwrap()).unwrap().dom;
        assert_eq!(child(&binary, "StringValue").name, text);
        let bytes = report.bytes;
        let saved = String::from_utf8(bytes.clone()).unwrap();
        assert_eq!(
            saved
                .matches("&#239;&#191;&#190;&#239;&#191;&#191;")
                .count(),
            if text.contains('\u{fffe}') { 3 } else { 0 },
            "{saved}"
        );
        for after in saved.split("]]>").skip(1) {
            assert!(after.starts_with("</"), "{text:?}: {saved}");
        }
        let loaded = load(&bytes).unwrap().dom;
        let value = child(&loaded, "StringValue");
        assert_eq!(value.name, read);
        assert_eq!(
            value.properties.get(&"Value".into()),
            Some(&Variant::String(read.into()))
        );
        assert_eq!(
            child(&loaded, "Script").properties.get(&"Source".into()),
            Some(&Variant::String(read.into()))
        );
    }
}

fn child<'a>(dom: &'a WeakDom, class: &str) -> &'a rbx_dom_weak::Instance {
    dom.descendants()
        .find(|instance| instance.class == class)
        .unwrap()
}

#[test]
fn xml_class_and_property_names_load_back() {
    let unchanged = |text| (text, text);
    for (text, read) in [
        unchanged("\u{1}\u{b}\u{10}\u{1f}"),
        unchanged("a\tb\nc\rd"),
        unchanged("\u{fffe}\u{ffff}"),
        unchanged("<\"&'>\u{fffe}\u{1}"),
        ("a\u{0}b", "a\u{FFFD}b"),
    ] {
        let class = format!("Future{text}Class");
        let property = format!("Later{text}Field");
        let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(
            InstanceBuilder::new(class.as_str()).with_property(property.as_str(), "value"),
        ));
        let report = save_with_report(&dom, Format::Xml).unwrap();
        let replaced = if text == read { 0 } else { 3 };
        assert_eq!(report.replaced.len(), replaced, "{text:?}");
        let loaded = load(&report.bytes).unwrap().dom;
        let instance = child(&loaded, &format!("Future{read}Class"));
        assert_eq!(
            instance
                .properties
                .get(&format!("Later{read}Field").as_str().into()),
            Some(&Variant::String("value".into())),
            "{text:?}"
        );
    }

    let dom = WeakDom::new(
        InstanceBuilder::new("DataModel").with_child(
            InstanceBuilder::new("Future")
                .with_property("a\u{0}", "nul")
                .with_property("a\u{FFFD}", "replacement"),
        ),
    );
    let loaded = load(&save_with_report(&dom, Format::Xml).unwrap().bytes)
        .unwrap()
        .dom;
    for (property, value) in [("a\u{FFFD}", "replacement"), ("a\u{FFFD}\u{FFFD}", "nul")] {
        assert_eq!(
            child(&loaded, "Future").properties.get(&property.into()),
            Some(&Variant::String(value.into()))
        );
    }
}

#[test]
fn xml_text_from_a_file_keeps_its_carriage_returns() {
    for (written, read) in [
        ("<![CDATA[a\r\nb\rc\n]]>", "a\r\nb\rc\n"),
        ("<![CDATA[\r\n]]>", "\r\n"),
        ("<![CDATA[a]]>\n", "a"),
        (
            "<![CDATA[a]]>&#13;<![CDATA[\nb ]]]]><![CDATA[>]]>&#16;<![CDATA[]]>",
            "a\r\nb ]]>\u{10}",
        ),
        ("<![CDATA[]]>&#13;<![CDATA[\nb]]>", "\r\nb"),
        ("<![CDATA[]]>&#13;<![CDATA[]]>", "\r"),
        (
            "<![CDATA[a]]>&#13;<![CDATA[]]>&#13;<![CDATA[b\n]]>",
            "a\r\rb\n",
        ),
    ] {
        let file = format!(
            "<roblox version=\"4\">\r\n<Item class=\"Script\" referent=\"1\">\r\n<Properties>\r\n<string name=\"Name\">S</string>\r\n<ProtectedString name=\"Source\">{written}</ProtectedString>\r\n<BinaryString name=\"Tags\"><![CDATA[YWI=\r\n]]></BinaryString>\r\n</Properties>\r\n</Item>\r\n<Item class=\"StringValue\" referent=\"2\">\r\n<Properties>\r\n<string name=\"Value\">{written}</string>\r\n</Properties>\r\n</Item>\r\n</roblox>"
        );
        let loaded = load(file.as_bytes()).unwrap().dom;
        for (class, property) in [("Script", "Source"), ("StringValue", "Value")] {
            assert_eq!(
                child(&loaded, class).properties.get(&property.into()),
                Some(&Variant::String(read.into())),
                "{class} {written:?}"
            );
        }
    }
}

#[test]
fn xml_text_reads_byte_references_and_line_ends_as_studio_writes_them() {
    for (written, read) in [
        (
            "&#195;&#169;&#195;&#168; &#228;&#184;&#173; &#240;&#159;&#152;&#128;",
            "éè 中 😀",
        ),
        ("caf&#195;&#169;\r\nline\r\n", "café\r\nline\r\n"),
        ("a\r\nb\rc\nd", "a\r\nb\rc\nd"),
        ("é😀 &#9786; &#x263A; &#233; a&#195;b", "é😀 ☺ ☺ é aÃb"),
        (
            "&#xC3;&#xA9; &amp;#195;&amp;#169; &#192;&#175;",
            "é &#195;&#169; À¯",
        ),
        ("&#256; &#128512;", "Ā 😀"),
        ("<![CDATA[&#195;&#169;]]>", "&#195;&#169;"),
        ("\r\n", ""),
        ("&#10;", "\n"),
        ("&#32;&#32;", "  "),
        ("&#9;&#x20;&#13;&#xA;", "\t \r\n"),
        (" \r\n\t", ""),
        ("\r\n<![CDATA[a]]>\r\n", "a"),
        ("<![CDATA[\r\n]]>", "\r\n"),
        ("<![CDATA[a]]>\n", "a"),
        ("a>\r\n", "a>\r\n"),
        ("\r\r\na\r\r\n", "\r\r\na\r\r\n"),
    ] {
        let file = format!(
            "<roblox version=\"4\">\r\n<Item class=\"Script\" referent=\"1\">\r\n<Properties>\r\n<string name=\"Name\">{written}</string>\r\n<ProtectedString name=\"Source\">{written}</ProtectedString>\r\n</Properties>\r\n</Item>\r\n</roblox>"
        );
        let loaded = load(file.as_bytes()).unwrap().dom;
        let script = child(&loaded, "Script");
        assert_eq!(script.name, read, "{written:?}");
        assert_eq!(
            script.properties.get(&"Source".into()),
            Some(&Variant::String(read.into())),
            "{written:?}"
        );
        let saved = save(&loaded, Format::Xml).unwrap();
        let reopened = load(&saved).unwrap().dom;
        assert_eq!(
            child(&reopened, "Script").properties.get(&"Source".into()),
            Some(&Variant::String(read.into())),
            "{written:?}"
        );
    }
}

#[test]
fn loading_a_file_empties_references_to_another_process_generated_meshes() {
    let stale = "rbxrookgenerated://1";
    let asset = "rbxassetid://1";
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let root = dom.root_ref();
    for instance in [
        InstanceBuilder::new("MeshPart")
            .with_name("Stale")
            .with_property("MeshContent", Content::from_uri(stale)),
        InstanceBuilder::new("MeshPart")
            .with_name("Asset")
            .with_property("MeshContent", Content::from_uri(asset)),
        InstanceBuilder::new("SpecialMesh")
            .with_name("Legacy")
            .with_property("MeshId", ContentId::from(stale)),
        InstanceBuilder::new("StringValue")
            .with_name("Text")
            .with_property("Value", stale),
    ] {
        dom.insert(root, instance);
    }
    for format in [Format::Xml, Format::Binary] {
        let loaded = load(&save(&dom, format).unwrap()).unwrap().dom;
        for (name, property, expected) in [
            ("Stale", "MeshContent", Variant::Content(Content::none())),
            (
                "Asset",
                "MeshContent",
                Variant::Content(Content::from_uri(asset)),
            ),
            ("Legacy", "MeshContent", Variant::Content(Content::none())),
            ("Text", "Value", Variant::String(stale.into())),
        ] {
            let instance = loaded
                .descendants()
                .find(|instance| instance.name == name)
                .unwrap();
            assert_eq!(
                instance.properties.get(&property.into()),
                Some(&expected),
                "{name} {format:?}"
            );
        }
    }
}

#[test]
fn a_whole_float_on_an_int_property_still_saves_as_binary() {
    let xml = br#"<roblox version="4"><Item class="SpawnLocation"><Properties>
        <float name="Duration">7</float></Properties></Item></roblox>"#;
    let loaded = rook_formats::load(xml).unwrap();
    let bytes = rook_formats::save(&loaded.dom, rook_formats::Format::Binary).unwrap();
    let again = rook_formats::load(&bytes).unwrap().dom;
    let spawn = again.descendants().find(|i| i.class == "SpawnLocation");
    assert_eq!(
        spawn.unwrap().properties.get(&"Duration".into()),
        Some(&rbx_types::Variant::Int32(7))
    );
}
