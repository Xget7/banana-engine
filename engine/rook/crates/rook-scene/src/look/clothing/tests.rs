//! Clothing as the scene draws it on a character's body parts, from files
//! taken as loaded (no packages needed).

use rook_types::{NormalId, Value};

use super::r15::COMPOSITING;
use super::*;

const BODY: &str = "rbxassetid://1";
const SHIRT: &str = "rbxassetid://2";

/// A character (a Model with a Humanoid, or without) with a MeshPart
/// named `name` wearing a Shirt; the image layers it draws, and the
/// scene's images.
fn dressed(name: &str, humanoid: bool) -> (Vec<PartInstance>, SceneCache) {
    dressed_as(name, "MeshPart", humanoid)
}

/// As [`dressed`], the body part of `class`.
fn dressed_as(name: &str, class: &str, humanoid: bool) -> (Vec<PartInstance>, SceneCache) {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let model = dom.create_by_name("Model").unwrap();
    dom.set_parent(model, Some(ws)).unwrap();
    if humanoid {
        let h = dom.create_by_name("Humanoid").unwrap();
        dom.set_parent(h, Some(model)).unwrap();
    }
    let part = dom.create_by_name(class).unwrap();
    dom.set_name(part, name.into()).unwrap();
    dom.set_parent(part, Some(model)).unwrap();
    let content = |url: &str| Value::Content(rook_types::Content::from_uri(url.to_owned()));
    if class == "MeshPart" {
        dom.set_property_by_name(part, "MeshContent", content(BODY))
            .unwrap();
    }
    let shirt = dom.create_by_name("Shirt").unwrap();
    dom.set_parent(shirt, Some(model)).unwrap();
    // As the avatar API gives some: with a space after it.
    let spaced = format!("{SHIRT} ");
    dom.set_property_by_name(shirt, "ShirtTemplateContent", content(&spaced))
        .unwrap();

    let resolver = Arc::new(Resolver::new(rook_content::Config::empty()));
    let mut cache = SceneCache::new(&dom, Floors::default(), resolver, Vec3::ZERO);
    let quad = Mesh {
        positions: vec![
            [0.0, 0.0, 0.0],
            [400.0, 0.0, 0.0],
            [400.0, 300.0, 0.0],
            [0.0, 300.0, 0.0],
        ],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Mesh::default()
    };
    let mut load_mesh = |url: &str, n: u8| {
        let r = ContentRef::parse(url).unwrap();
        cache.files.loaded_for_test((r, Want::Mesh), [n; 32]);
        cache
            .scene
            .meshes
            .insert(MeshHash([n; 32]), Arc::new(quad.clone()));
    };
    load_mesh(BODY, 1);
    for region in [
        "R15CompositTorsoBase.mesh",
        "R15CompositLeftArmBase.mesh",
        "R15CompositRightArmBase.mesh",
    ] {
        load_mesh(&format!("{COMPOSITING}{region}"), 3);
    }
    let red = ::image::RgbaImage::from_pixel(4, 4, ::image::Rgba([255, 0, 0, 255]));
    let image = Arc::new(Image::from_rgba(red, ImageFormat::Png, 4).unwrap());
    let key = (ContentRef::parse(SHIRT).unwrap(), Want::Image);
    cache.wardrobe.kept.insert(key.clone(), None);
    cache.wardrobe.keep(&key, &image);
    cache.files.loaded_for_test(key, [2; 32]);

    let images = cache.part(&dom, part).unwrap().images;
    (images.into_iter().map(|(layer, _)| layer).collect(), cache)
}

/// A character's torso and arms draw its Shirt over themselves through
/// their mesh's UVs, under any Decal, in a painted image the renderer gets.
#[test]
fn a_characters_body_parts_draw_its_shirt_through_their_uvs() {
    for name in ["UpperTorso", "LeftHand", "RightUpperArm"] {
        let (layers, cache) = dressed(name, true);
        assert_eq!(layers.len(), 1, "{name}");
        let Layer::Image {
            image,
            placement,
            z,
            ..
        } = layers[0].layer
        else {
            panic!("{name}: {:?}", layers[0].layer);
        };
        assert_eq!(placement, ImagePlacement::MeshUv, "{name}");
        assert_eq!(z, CLOTHING_Z, "{name}");
        let info = cache.images.info(image).expect("painted");
        assert_eq!(info.average, [1.0, 0.0, 0.0], "{name}");
    }
}

/// A Shirt doesn't reach the legs, nor a part outside a character.
#[test]
fn a_shirt_stays_off_legs_and_off_parts_outside_characters() {
    assert!(dressed("LeftUpperLeg", true).0.is_empty());
    assert!(dressed("UpperTorso", false).0.is_empty());
}

/// An R6 body part draws its Shirt on each face of its box, each face's
/// own rectangle of the template.
#[test]
fn an_r6_body_part_draws_its_shirt_on_each_face() {
    let (layers, cache) = dressed_as("Torso", "Part", true);
    let faces: Vec<_> = (layers.iter())
        .map(|l| match l.layer {
            Layer::Image {
                placement: ImagePlacement::Face(face),
                image,
                z,
                ..
            } => {
                assert_eq!(z, CLOTHING_Z);
                assert!(cache.images.info(image).is_some());
                face
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(faces, NormalId::ALL);
    assert!(dressed_as("Left Leg", "Part", true).0.is_empty());
}

/// Each face takes its rectangle of the template; the Bottom's DOWN is
/// turned half round, so its edge meeting FRONT lies along the box's front.
#[test]
fn r6_faces_take_their_rectangles_and_the_bottom_turns() {
    let uv_at = |mesh: &Mesh, corner: usize| mesh.uvs[corner];
    let front = r6::face_quad(NormalId::Front, [231, 74, 128, 128]);
    // The canvas' top-left takes the rectangle's top-left.
    assert_eq!(uv_at(&front, 3), [231.0 / 585.0, 74.0 / 559.0]);
    let bottom = r6::face_quad(NormalId::Bottom, [231, 204, 128, 64]);
    assert_eq!(uv_at(&bottom, 3), [359.0 / 585.0, 268.0 / 559.0]);
}
