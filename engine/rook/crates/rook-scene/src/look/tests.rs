use rook_types::{Color3, Content, Material, MeshType, NormalId, Value, Vector3};

use super::*;
use crate::content::pending::Settled;

/// A dom with a Marble part, and what `part` makes of it.
fn drawn_material(mesh: impl FnOnce(&mut Dom, InstanceId)) -> Material {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let part = dom.create_by_name("Part").unwrap();
    dom.set_parent(part, Some(ws)).unwrap();
    let marble = Value::Enum(Material::Marble.value());
    dom.set_property_by_name(part, "Material", marble).unwrap();
    mesh(&mut dom, part);
    let content = Arc::new(Resolver::new(rook_content::Config::empty()));
    let mut cache = SceneCache::new(&dom, Floors::default(), content, Vec3::ZERO);
    cache.part(&dom, part).unwrap().part.material
}

fn add_mesh(dom: &mut Dom, part: InstanceId, class: &str, mesh_type: Option<MeshType>, url: &str) {
    let mesh = dom.create_by_name(class).unwrap();
    dom.set_parent(mesh, Some(part)).unwrap();
    if let Some(mesh_type) = mesh_type {
        dom.set_property_by_name(mesh, "MeshType", Value::Enum(mesh_type as u32))
            .unwrap();
    }
    if !url.is_empty() {
        let content = rook_types::Content::from_uri(url.to_owned());
        dom.set_property_by_name(mesh, "MeshContent", Value::Content(content))
            .unwrap();
    }
}

/// File meshes, the empty-`MeshId` box and the Head leave the part's
/// material out; the primitive shapes and a part without a mesh draw it.
#[test]
fn only_primitive_meshes_draw_their_parts_material() {
    use MeshType::*;
    let file = "rbxasset://rook/none.mesh";
    let plain = [
        ("SpecialMesh", Some(FileMesh), file),
        ("SpecialMesh", Some(FileMesh), ""),
        ("SpecialMesh", Some(Head), ""),
        ("FileMesh", None, file),
    ];
    for (class, mesh_type, url) in plain {
        let drawn = drawn_material(|dom, part| add_mesh(dom, part, class, mesh_type, url));
        assert_eq!(
            drawn,
            Material::SmoothPlastic,
            "{class} {mesh_type:?} {url}"
        );
    }
    for mesh_type in [Sphere, Brick, Cylinder, Wedge] {
        let drawn = drawn_material(|dom, part| {
            add_mesh(dom, part, "SpecialMesh", Some(mesh_type), "");
        });
        assert_eq!(drawn, Material::Marble, "{mesh_type:?}");
    }
    assert_eq!(drawn_material(|_, _| ()), Material::Marble);
}

#[test]
fn a_mesh_parts_double_sided_reaches_its_mesh() {
    let drawn = |double_sided: bool| {
        let mut dom = Dom::new();
        let ws = dom.get_service("Workspace").unwrap();
        let part = dom.create_by_name("MeshPart").unwrap();
        dom.set_parent(part, Some(ws)).unwrap();
        let url = rook_types::Content::from_uri("rbxasset://rook/none.mesh".to_owned());
        dom.set_property_by_name(part, "MeshContent", Value::Content(url))
            .unwrap();
        let one = Vector3::new(1.0, 1.0, 1.0);
        dom.set_property_by_name(part, "InitialSize", Value::Vector3(one))
            .unwrap();
        dom.set_property_by_name(part, "DoubleSided", Value::Bool(double_sided))
            .unwrap();
        let content = Arc::new(Resolver::new(rook_content::Config::empty()));
        let mut cache = SceneCache::new(&dom, Floors::default(), content, Vec3::ZERO);
        let settled = Settled::File(rook_render::MeshHash([1; 32]));
        cache.shown.insert(
            part,
            Shown {
                mesh: part,
                settled,
            },
        );
        cache.part(&dom, part).unwrap().part.double_sided
    };
    assert!(drawn(true));
    assert!(!drawn(false));
}

/// A part is drawn in the world of its nearest ViewportFrame, else in
/// Workspace's if it's in Workspace; anywhere else, not at all
/// (docs/behavior/gui/viewport-frames.md).
#[test]
fn parts_are_drawn_in_their_nearest_frames_world() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let gui = dom.get_service("StarterGui").unwrap();
    let make = |dom: &mut Dom, class: &str, parent: InstanceId| {
        let id = dom.create_by_name(class).unwrap();
        dom.set_parent(id, Some(parent)).unwrap();
        id
    };
    let outer = make(&mut dom, "ViewportFrame", gui);
    let model = make(&mut dom, "WorldModel", outer);
    let framed = make(&mut dom, "Part", model);
    let inner = make(&mut dom, "ViewportFrame", model);
    let nested = make(&mut dom, "Part", inner);
    let in_workspace = make(&mut dom, "ViewportFrame", ws);
    let walled = make(&mut dom, "Part", in_workspace);
    let plain = make(&mut dom, "Part", ws);
    let stored = make(&mut dom, "Part", gui);
    let loose = dom.create_by_name("Part").unwrap();
    let content = Arc::new(Resolver::new(rook_content::Config::empty()));
    let mut cache = SceneCache::new(&dom, Floors::default(), content, Vec3::ZERO);
    let mut space = |id| cache.part(&dom, id).map(|d| d.part.space);
    let key = |frame: InstanceId| Space::Viewport(frame.to_ref().0);
    assert_eq!(space(framed), Some(key(outer)));
    assert_eq!(space(nested), Some(key(inner)));
    assert_eq!(space(walled), Some(key(in_workspace)));
    assert_eq!(space(plain), Some(Space::Workspace));
    assert_eq!(space(stored), None);
    assert_eq!(space(loose), None);
}

/// A MeshPart named Head, its mesh failing to load (an unreadable URL
/// fails at once), in a model with a Humanoid or not; what it draws.
fn failed_head(in_character: bool) -> PartInstance {
    failed_head_with(in_character, |_, _| ()).1
}

/// As [`failed_head`], with `extra` adding to the head first; also
/// whether it wears the default face.
fn failed_head_with(
    in_character: bool,
    extra: impl FnOnce(&mut Dom, InstanceId),
) -> (bool, PartInstance) {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let model = dom.create_by_name("Model").unwrap();
    dom.set_parent(model, Some(ws)).unwrap();
    if in_character {
        let humanoid = dom.create_by_name("Humanoid").unwrap();
        dom.set_parent(humanoid, Some(model)).unwrap();
    }
    let head = dom.create_by_name("MeshPart").unwrap();
    dom.set_name(head, "Head".into()).unwrap();
    dom.set_parent(head, Some(model)).unwrap();
    let url = rook_types::Content::from_uri("not a url".to_owned());
    dom.set_property_by_name(head, "MeshContent", Value::Content(url))
        .unwrap();
    let size = Vector3::new(1.2, 1.2, 1.2);
    dom.set_property_by_name(head, "Size", Value::Vector3(size))
        .unwrap();
    extra(&mut dom, head);
    let content = Arc::new(Resolver::new(rook_content::Config::empty()));
    let mut cache = SceneCache::new(&dom, Floors::default(), content, Vec3::ZERO);
    let part = cache.part(&dom, head).unwrap().part;
    (decals::default_face(&dom, head, &part).is_some(), part)
}

/// A character's head whose mesh can't be had draws the classic head
/// fitted to its box rather than nothing, so the character keeps a head
/// (Rook's choice: Roblox's own heads always load there); any other
/// MeshPart that fails draws nothing, as in Studio.
#[test]
fn a_characters_head_that_fails_draws_the_classic_head() {
    let head = failed_head(true);
    assert_eq!(head.shape, DrawShape::Head);
    assert_eq!(head.transparency, 0.0);
    assert!(
        (head.size - Vec3::splat(0.96)).abs().max_element() < 1e-5,
        "{}",
        head.size
    );
    assert_eq!(failed_head(false).transparency, 1.0);
}

/// That classic head wears the default face unless it has a face Decal of
/// its own.
#[test]
fn a_fallback_head_wears_the_default_face_unless_it_has_one() {
    assert!(failed_head_with(true, |_, _| ()).0);
    let (with_own, _) = failed_head_with(true, |dom, head| {
        let face = dom.create_by_name("Decal").unwrap();
        dom.set_name(face, "face".into()).unwrap();
        dom.set_parent(face, Some(head)).unwrap();
    });
    assert!(!with_own);
    assert!(!failed_head_with(false, |_, _| ()).0);
}

/// An R6 character's head (a Part with a SpecialMesh) given a file mesh
/// that can't be had keeps the classic head, as a MeshPart head does.
#[test]
fn an_r6_head_whose_file_mesh_fails_draws_the_classic_head() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let model = dom.create_by_name("Model").unwrap();
    dom.set_parent(model, Some(ws)).unwrap();
    let humanoid = dom.create_by_name("Humanoid").unwrap();
    dom.set_parent(humanoid, Some(model)).unwrap();
    let head = dom.create_by_name("Part").unwrap();
    dom.set_name(head, "Head".into()).unwrap();
    dom.set_parent(head, Some(model)).unwrap();
    let size = Vector3::new(2.0, 1.0, 1.0);
    dom.set_property_by_name(head, "Size", Value::Vector3(size))
        .unwrap();
    add_mesh(
        &mut dom,
        head,
        "SpecialMesh",
        Some(MeshType::FileMesh),
        "not a url",
    );
    let content = Arc::new(Resolver::new(rook_content::Config::empty()));
    let mut cache = SceneCache::new(&dom, Floors::default(), content, Vec3::ZERO);
    let drawn = cache.part(&dom, head).unwrap().part;
    assert_eq!(drawn.shape, DrawShape::Head);
    assert_eq!(drawn.transparency, 0.0);
    // With no face Decal, it wears the default face too.
    assert!(decals::default_face(&dom, head, &drawn).is_some());
}

/// A part with a Decal on it that `setup` configures, and the image layers
/// the scene draws for it, with `seeded` URLs taken as loaded images.
fn decal_layers(
    setup: impl FnOnce(&mut Dom, InstanceId, InstanceId),
    seeded: &[(&str, [u8; 32])],
) -> Vec<PartInstance> {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let part = dom.create_by_name("Part").unwrap();
    dom.set_parent(part, Some(ws)).unwrap();
    let decal = dom.create_by_name("Decal").unwrap();
    dom.set_parent(decal, Some(part)).unwrap();
    setup(&mut dom, part, decal);
    let resolver = Arc::new(Resolver::new(rook_content::Config::empty()));
    let mut cache = SceneCache::new(&dom, Floors::default(), resolver, Vec3::ZERO);
    for (url, hash) in seeded {
        let key = (ContentRef::parse(url).unwrap(), Want::Texture(0));
        cache.files.loaded_for_test(key, *hash);
    }
    cache
        .part(&dom, part)
        .unwrap()
        .images
        .into_iter()
        .map(|(layer, _)| layer)
        .collect()
}

/// What a Decal's image layer carries: its image, where it goes and how it
/// shades.
fn image_of(layer: &PartInstance) -> (ImageHash, ImagePlacement, i32, bool) {
    let Layer::Image {
        image,
        placement,
        z,
        on_transparent,
    } = layer.layer
    else {
        panic!("not an image: {:?}", layer.layer);
    };
    (image, placement, z, on_transparent)
}

/// A Decal draws its `TextureContent` on its face, tinted by `Color3`,
/// faded by `Transparency`, ordered by `ZIndex`, and on a see-through part
/// sorted with it.
#[test]
fn a_decal_layers_its_image_with_its_properties() {
    let url = "rbxassetid://171";
    let layers = decal_layers(
        |dom, _, decal| {
            dom.set_property_by_name(
                decal,
                "TextureContent",
                Value::Content(Content::from_uri(url.to_owned())),
            )
            .unwrap();
            dom.set_property_by_name(decal, "Face", Value::Enum(NormalId::Top as u32))
                .unwrap();
            dom.set_property_by_name(
                decal,
                "Color3",
                Value::Color3(Color3::new(0.5, 0.25, 0.125)),
            )
            .unwrap();
            dom.set_property_by_name(decal, "Transparency", Value::Float32(0.25))
                .unwrap();
            dom.set_property_by_name(decal, "ZIndex", Value::Int32(4))
                .unwrap();
        },
        &[(url, [9; 32])],
    );
    assert_eq!(layers.len(), 1);
    assert_eq!(
        image_of(&layers[0]),
        (
            ImageHash([9; 32]),
            ImagePlacement::Face(NormalId::Top),
            4,
            false
        )
    );
    assert_eq!(layers[0].color, [0.5, 0.25, 0.125]);
    assert_eq!(layers[0].transparency, 0.25);

    let layers = decal_layers(
        |dom, part, decal| {
            dom.set_property_by_name(
                decal,
                "TextureContent",
                Value::Content(Content::from_uri(url.to_owned())),
            )
            .unwrap();
            dom.set_property_by_name(part, "Transparency", Value::Float32(0.5))
                .unwrap();
            dom.set_property_by_name(decal, "LocalTransparencyModifier", Value::Float32(0.5))
                .unwrap();
        },
        &[(url, [9; 32])],
    );
    assert!(image_of(&layers[0]).3, "on a see-through part");
    assert_eq!(layers[0].transparency, 0.5);
}

/// A Decal with no face draws on the Front, and one with a face the enum no
/// longer has does too.
#[test]
fn a_decal_without_a_face_draws_on_the_front() {
    for face in [None, Some(7)] {
        let layers = decal_layers(
            |dom, _, decal| {
                dom.set_property_by_name(
                    decal,
                    "TextureContent",
                    Value::Content(Content::from_uri("rbxassetid://172".to_owned())),
                )
                .unwrap();
                if let Some(face) = face {
                    dom.set_property_by_name(decal, "Face", Value::Enum(face))
                        .unwrap();
                }
            },
            &[("rbxassetid://172", [10; 32])],
        );
        assert_eq!(
            image_of(&layers[0]).1,
            ImagePlacement::Face(NormalId::Front)
        );
    }
}

/// A Decal draws the image in `ColorMapContent` when `TextureContent` has
/// none (creator-docs: the applied image texture is determined by
/// `ColorMapContent`), and `TextureContent` wins when both are set.
#[test]
fn a_decal_draws_its_color_map_content() {
    let (texture, color_map) = ("rbxassetid://173", "rbxassetid://174");
    let layers = decal_layers(
        |dom, _, decal| {
            dom.set_property_by_name(
                decal,
                "ColorMapContent",
                Value::Content(Content::from_uri(color_map.to_owned())),
            )
            .unwrap();
        },
        &[(color_map, [11; 32])],
    );
    assert_eq!(layers.len(), 1);
    assert_eq!(image_of(&layers[0]).0, ImageHash([11; 32]));

    let layers = decal_layers(
        |dom, _, decal| {
            dom.set_property_by_name(
                decal,
                "TextureContent",
                Value::Content(Content::from_uri(texture.to_owned())),
            )
            .unwrap();
            dom.set_property_by_name(
                decal,
                "ColorMapContent",
                Value::Content(Content::from_uri(color_map.to_owned())),
            )
            .unwrap();
        },
        &[(texture, [12; 32]), (color_map, [11; 32])],
    );
    assert_eq!(image_of(&layers[0]).0, ImageHash([12; 32]));
}

/// A Decal whose image isn't loaded draws nothing.
#[test]
fn a_decal_without_its_image_draws_nothing() {
    let layers = decal_layers(
        |dom, _, decal| {
            dom.set_property_by_name(
                decal,
                "TextureContent",
                Value::Content(Content::from_uri("rbxassetid://175".to_owned())),
            )
            .unwrap();
        },
        &[],
    );
    assert!(layers.is_empty());
}
