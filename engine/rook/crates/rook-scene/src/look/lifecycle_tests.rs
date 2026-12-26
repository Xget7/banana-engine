#![expect(
    clippy::disallowed_methods,
    reason = "the test makes and removes its own cache folder"
)]

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;

use glam::Vec3;
use rook_content::decode::image::Image;
use rook_content::decode::mesh::Mesh;
use rook_content::resolver::cache::Cache;
use rook_content::{Config, Resolver};
use rook_dom::{Dom, InstanceId};
use rook_engine::{DataModel, Options};
use rook_render::{DrawShape, ImageHash, MeshHash};
use rook_types::{Content, Material, Value, Vector3};

use crate::SceneCache;

const SHEET: &str = "version 1.00\n2\n\
[0,0,0][0,0,1][0.125,0.25,0][4,0,0][0,0,1][0.875,0.25,0][0,2,0][0,0,1][0.125,0.75,0]\
[4,0,0][0,0,1][0.875,0.25,0][4,2,0][0,0,1][0.875,0.625,0][0,2,0][0,0,1][0.125,0.75,0]\n";
const MESH: u64 = 11;
const TEXTURE: u64 = 12;
const COLOR_MAP: u64 = 13;
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

#[derive(Debug, Clone, PartialEq)]
struct Look {
    mesh: MeshHash,
    vertices: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    texture: Option<ImageHash>,
    color_map: Option<ImageHash>,
    studs_per_tile: [f32; 2],
}

fn png(color: [u8; 4]) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(4, 4, image::Rgba(color))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

fn assets() -> (PathBuf, Arc<Resolver>) {
    let dir = std::env::temp_dir()
        .join("rook-scene-tests")
        .join(format!("lifecycle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = Cache::open(&dir).unwrap();
    for (id, bytes) in [
        (MESH, SHEET.as_bytes().to_vec()),
        (TEXTURE, png(RED)),
        (COLOR_MAP, png(BLUE)),
    ] {
        cache.put(&format!("asset-{id}"), &bytes, "u").unwrap();
    }
    let mut config = Config::empty();
    config.cache_dir = Some(dir.clone());
    (dir, Arc::new(Resolver::new(config)))
}

fn set(dom: &mut Dom, id: InstanceId, name: &str, value: Value) {
    dom.set_property_by_name(id, name, value).unwrap();
}

fn asset(id: u64) -> Value {
    Value::Content(Content::from_uri(format!("rbxassetid://{id}")))
}

fn saved(dom: &Dom) -> Vec<u8> {
    let weak = rook_formats::from_dom(dom, dom.children(dom.root()));
    rook_formats::save(&weak, rook_formats::Format::Binary).unwrap()
}

fn place() -> Vec<u8> {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let materials = dom.get_service("MaterialService").unwrap();
    let plastic = Value::Enum(Material::Plastic.value());
    let variant = dom.create_by_name("MaterialVariant").unwrap();
    dom.set_name(variant, "Lifecycle".into()).unwrap();
    set(&mut dom, variant, "BaseMaterial", plastic.clone());
    set(&mut dom, variant, "ColorMapContent", asset(COLOR_MAP));
    set(&mut dom, variant, "StudsPerTile", Value::Float32(4.0));
    dom.set_parent(variant, Some(materials)).unwrap();
    let size = Value::Vector3(Vector3::new(2.0, 2.0, 2.0));
    for name in ["Mesh", "Twin"] {
        let part = dom.create_by_name("MeshPart").unwrap();
        dom.set_name(part, name.into()).unwrap();
        for (property, value) in [
            ("Size", size.clone()),
            ("InitialSize", size.clone()),
            ("Anchored", Value::Bool(true)),
            ("MeshContent", asset(MESH)),
            ("TextureContent", asset(TEXTURE)),
            ("Material", plastic.clone()),
            (
                "MaterialVariantSerialized",
                Value::String("Lifecycle".into()),
            ),
        ] {
            set(&mut dom, part, property, value);
        }
        dom.set_parent(part, Some(workspace)).unwrap();
    }
    saved(&dom)
}

fn open(place: &[u8], content: &Arc<Resolver>) -> (DataModel, SceneCache) {
    let mut dm = DataModel::load_place(place, &Options::default()).unwrap();
    let mut cache = SceneCache::for_data_model(&mut dm, content, Vec3::ZERO);
    cache.load_all(&dm, Vec3::ZERO);
    (dm, cache)
}

fn named(dm: &DataModel, name: &str) -> InstanceId {
    let world = dm.runtime().world();
    let workspace = world.dom.find_service("Workspace").unwrap();
    world.dom.find_first_child(workspace, name, false).unwrap()
}

fn look(cache: &SceneCache, id: InstanceId) -> Look {
    let part = cache.scene.parts[cache.index[&id]];
    let DrawShape::File(hash) = part.shape else {
        panic!("expected a mesh, got {:?}", part.shape);
    };
    let mesh = &cache.scene.meshes[&hash];
    Look {
        mesh: hash,
        vertices: mesh
            .positions
            .iter()
            .map(|&p| (Vec3::from(p) * part.size).to_array())
            .collect(),
        uvs: mesh.uvs.clone(),
        indices: mesh.indices.clone(),
        texture: part.texture,
        color_map: part.maps.color,
        studs_per_tile: part.maps.studs_per_tile.to_array(),
    }
}

fn drawn(cache: &SceneCache, mesh: MeshHash) -> usize {
    cache
        .scene
        .parts
        .iter()
        .filter(|part| part.shape == DrawShape::File(mesh) && part.transparency < 1.0)
        .count()
}

#[test]
fn a_saved_textured_mesh_keeps_its_look_through_resize_reopen_and_destroy() {
    let (dir, content) = assets();
    let source = Mesh::decode(SHEET.as_bytes()).unwrap();
    let scaled = |by: Vec3| -> Vec<[f32; 3]> {
        source
            .positions
            .iter()
            .map(|&p| (Vec3::from(p) * by).to_array())
            .collect()
    };

    let (mut dm, mut cache) = open(&place(), &content);
    let (mesh, twin) = (named(&dm, "Mesh"), named(&dm, "Twin"));
    let loaded = look(&cache, mesh);
    assert_eq!(loaded.vertices, scaled(Vec3::ONE), "loaded geometry");
    assert_eq!(loaded.uvs, source.uvs, "loaded UVs");
    assert_eq!(loaded.indices, source.indices, "loaded triangles");
    assert_eq!(loaded.studs_per_tile, [4.0, 4.0], "the variant's tiling");
    let images: Vec<(ImageHash, Arc<Image>)> = cache.images.take_fresh();
    let first_pixel = |hash: Option<ImageHash>| -> Option<Vec<u8>> {
        let (_, image) = images.iter().find(|(h, _)| Some(*h) == hash)?;
        Some(image.mips[0][..4].to_vec())
    };
    assert_eq!(first_pixel(loaded.texture), Some(RED.to_vec()), "texture");
    assert_eq!(
        first_pixel(loaded.color_map),
        Some(BLUE.to_vec()),
        "the variant's color map"
    );

    dm.run_extra_script("workspace.Mesh.Size = Vector3.new(4, 6, 8)")
        .unwrap();
    let _ = cache.update(&mut dm, Vec3::ZERO);
    let resized = look(&cache, mesh);
    let expected = Look {
        vertices: scaled(Vec3::new(2.0, 3.0, 4.0)),
        ..loaded.clone()
    };
    assert_eq!(resized, expected, "after resize");
    assert_eq!(look(&cache, twin), loaded, "the other part is not resized");

    let bytes = saved(&dm.runtime().world().dom);
    let (mut dm, mut cache) = open(&bytes, &content);
    let (mesh, twin) = (named(&dm, "Mesh"), named(&dm, "Twin"));
    assert_eq!(look(&cache, mesh), resized, "after save and reopen");
    assert_eq!(look(&cache, twin), loaded, "the other part after reopen");
    assert_eq!(drawn(&cache, loaded.mesh), 2);

    dm.run_extra_script("workspace.Mesh:Destroy()").unwrap();
    let _ = cache.update(&mut dm, Vec3::ZERO);
    assert!(!cache.index.contains_key(&mesh));
    assert_eq!(drawn(&cache, loaded.mesh), 1, "after destroying one");
    assert_eq!(look(&cache, twin), loaded, "the survivor");
    dm.run_extra_script("workspace.Twin:Destroy()").unwrap();
    let _ = cache.update(&mut dm, Vec3::ZERO);
    assert_eq!(drawn(&cache, loaded.mesh), 0, "after destroying both");

    std::fs::remove_dir_all(dir).unwrap();
}
