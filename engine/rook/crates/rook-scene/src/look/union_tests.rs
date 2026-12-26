use std::io::Write;
use std::sync::Arc;

use glam::{Mat3, Vec3};
use rook_content::Resolver;
use rook_content::decode::mesh::Mesh;
use rook_dom::{Dom, InstanceId};
use rook_engine::{DataModel, Options};
use rook_render::{Camera, DrawShape, MeshHash, Renderer, SceneChange};
use rook_types::{CFrame, SharedString, Value, Vector3};

use crate::{Floors, SceneCache};

const MAKE_UNION: &str = r#"
local gs = game:GetService("GeometryService")
local a = Instance.new("Part")
a.Anchored = true
a.Size = Vector3.new(4, 4, 4)
a.Color = Color3.new(1, 0.2, 0.1)
local b = Instance.new("Part")
b.Anchored = true
b.Size = Vector3.new(4, 4, 4)
b.Position = Vector3.new(2, 2, 2)
local u = gs:UnionAsync(a, {b}, {SplitApart = false})[1]
u.Name = "LocalUnion"
u.Anchored = true
u.UsePartColor = true
u.Color = Color3.new(1, 0, 0)
u.Material = Enum.Material.Neon
u.Parent = workspace
"#;

fn scripted(source: &str) -> DataModel {
    let dm = DataModel::new(&Options::default()).unwrap();
    dm.run_extra_script(source).unwrap();
    dm
}

fn named(dm: &DataModel, name: &str) -> InstanceId {
    let world = dm.runtime().world();
    let workspace = world.dom.find_service("Workspace").unwrap();
    world.dom.find_first_child(workspace, name, false).unwrap()
}

fn empty_content() -> Arc<Resolver> {
    Arc::new(Resolver::new(rook_content::Config::empty()))
}

fn bounds(mesh: &Mesh) -> (Vec3, Vec3) {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for &p in &mesh.positions {
        let p = Vec3::from(p);
        lo = lo.min(p);
        hi = hi.max(p);
    }
    (lo, hi)
}

fn volume(mesh: &Mesh) -> f64 {
    let mut sum = 0.0_f64;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let p = |i: u32| mesh.positions[i as usize].map(f64::from);
        let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
        sum += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    sum.abs() / 6.0
}

fn crosses(mesh: &Mesh, origin: Vec3, dir: Vec3, tri: [u32; 3]) -> bool {
    let p = |i: u32| Vec3::from(mesh.positions[i as usize]);
    let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
    let e1 = b - a;
    let e2 = c - a;
    let pv = dir.cross(e2);
    let det = e1.dot(pv);
    if det.abs() < 1e-9 {
        return false;
    }
    let inv = 1.0 / det;
    let tv = origin - a;
    let u = tv.dot(pv) * inv;
    if !(-1e-6..=1.0 + 1e-6).contains(&u) {
        return false;
    }
    let qv = tv.cross(e1);
    let v = dir.dot(qv) * inv;
    if v < -1e-6 || u + v > 1.0 + 1e-6 {
        return false;
    }
    let t = e2.dot(qv) * inv;
    t > 1e-5
}

fn inside(mesh: &Mesh, point: Vec3) -> bool {
    let dir = Vec3::new(0.371_390_7, 0.557_086, 0.742_781_4).normalize();
    let hits = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|&&tri| crosses(mesh, point, dir, tri))
        .count();
    hits % 2 == 1
}

fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * width + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

#[test]
fn union_async_local_mesh_extracts_and_renders_concavely() {
    let mut dm = scripted(MAKE_UNION);
    let union = named(&dm, "LocalUnion");
    let content = empty_content();
    let mut cache = SceneCache::for_data_model(&mut dm, &content, Vec3::new(1.0, 1.0, 20.0));
    let index = *cache.index.get(&union).expect("union is drawn");
    let part = cache.scene.parts[index];
    let DrawShape::File(hash) = part.shape else {
        panic!("local union should draw a file mesh, got {:?}", part.shape);
    };
    assert_eq!(part.transparency, 0.0);
    assert_eq!(part.color, [1.0, 0.0, 0.0]);
    assert!(!part.vertex_colors);

    let bytes = dm
        .runtime()
        .world()
        .dom
        .binary_property(union, "MeshData")
        .unwrap();
    let decoded = Mesh::decode(&bytes).unwrap();
    let mesh = cache.scene.meshes.get(&hash).expect("local mesh in scene");
    assert_eq!(mesh.positions, decoded.positions);
    assert_eq!(mesh.indices, decoded.indices);
    assert_eq!(mesh.colors, decoded.colors);
    let (lo, hi) = bounds(mesh);
    assert!((lo - Vec3::splat(-2.0)).length() < 1e-4, "{lo}");
    assert!((hi - Vec3::splat(4.0)).length() < 1e-4, "{hi}");
    assert!((volume(mesh) - 120.0).abs() < 1e-2, "{}", volume(mesh));
    assert!(mesh.indices.len() > 36, "a box would have 36 indices");
    assert!(inside(mesh, Vec3::new(1.0, 1.0, 1.0)));
    assert!(!inside(mesh, Vec3::new(-1.0, 3.0, 1.0)));
    assert!(!inside(mesh, Vec3::new(3.0, -1.0, 1.0)));

    let Ok(mut renderer) = Renderer::headless() else {
        return;
    };
    cache.show_all(&mut renderer);
    renderer.finish_uploads();
    let camera = Camera {
        fov_y: 20.0,
        ..Camera::look_at(Vec3::new(1.0, 1.0, 20.0), Vec3::new(1.0, 1.0, 0.0))
    };
    let pixels = renderer.render_to_image(64, 64, &camera).unwrap();
    let center = pixel(&pixels, 64, 32, 32);
    assert!(
        center[0] > 100 && center[0] > center[1] + 40 && center[0] > center[2] + 40,
        "union center should be red: {center:?}"
    );
    let concave = pixel(&pixels, 64, 14, 14);
    assert!(
        !(concave[0] > concave[1] + 30 && concave[0] > concave[2] + 30),
        "missing corner of the bounding box must stay empty: {concave:?}"
    );
}

#[test]
fn local_union_transform_and_size_scale_are_extracted() {
    let mut dm = scripted(MAKE_UNION);
    let union = named(&dm, "LocalUnion");
    let content = empty_content();
    let mut cache = SceneCache::for_data_model(&mut dm, &content, Vec3::ZERO);
    let index = *cache.index.get(&union).unwrap();
    let DrawShape::File(hash) = cache.scene.parts[index].shape else {
        panic!("expected local mesh");
    };
    dm.run_extra_script(
        r#"
        local u = workspace.LocalUnion
        u.CFrame = CFrame.new(5, 6, 7) * CFrame.Angles(0, math.rad(90), 0)
        u.Size = Vector3.new(12, 6, 3)
        "#,
    )
    .unwrap();
    let update = cache.update(&mut dm, Vec3::ZERO);
    let SceneChange::Parts { changed, .. } = update.change else {
        panic!("transform should redraw the part");
    };
    assert!(changed.contains(&index), "{changed:?}");
    let part = cache.scene.parts[index];
    assert_eq!(part.shape, DrawShape::File(hash));
    assert!(part.position.abs_diff_eq(Vec3::new(5.0, 6.0, 7.0), 1e-5));
    let expected = Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2);
    for (got, want) in [
        (part.rotation.x_axis, expected.x_axis),
        (part.rotation.y_axis, expected.y_axis),
        (part.rotation.z_axis, expected.z_axis),
    ] {
        assert!(got.abs_diff_eq(want, 1e-5), "{got} != {want}");
    }
    assert!(
        part.size.abs_diff_eq(Vec3::new(2.0, 1.0, 0.5), 1e-5),
        "{}",
        part.size
    );
    assert!(cache.scene.meshes.contains_key(&hash));
    assert!(update.dropped.is_empty());
}

#[test]
fn substituting_local_union_geometry_replaces_the_extracted_mesh() {
    let mut dm = scripted(MAKE_UNION);
    let target = named(&dm, "LocalUnion");
    dm.run_extra_script(
        r#"
        local gs = game:GetService("GeometryService")
        local a = Instance.new("Part")
        a.Anchored = true
        a.Size = Vector3.new(4, 4, 4)
        local b = Instance.new("Part")
        b.Anchored = true
        b.Size = Vector3.new(4, 4, 4)
        b.Position = Vector3.new(1, 0, 0)
        local source = gs:UnionAsync(a, {b}, {SplitApart = false})[1]
        source.Name = "SourceUnion"
        source.Anchored = true
        source.Parent = workspace
        "#,
    )
    .unwrap();
    let source = named(&dm, "SourceUnion");
    let content = empty_content();
    let mut cache = SceneCache::for_data_model(&mut dm, &content, Vec3::ZERO);
    let target_index = *cache.index.get(&target).unwrap();
    let source_index = *cache.index.get(&source).unwrap();
    let DrawShape::File(old_hash) = cache.scene.parts[target_index].shape else {
        panic!("target should draw a local mesh");
    };
    let DrawShape::File(source_hash) = cache.scene.parts[source_index].shape else {
        panic!("source should draw a local mesh");
    };
    assert_ne!(old_hash, source_hash);
    assert!(cache.scene.meshes.contains_key(&old_hash));
    assert!(cache.scene.meshes.contains_key(&source_hash));

    dm.run_extra_script("workspace.LocalUnion:SubstituteGeometry(workspace.SourceUnion)")
        .unwrap();
    let update = cache.update(&mut dm, Vec3::ZERO);
    let SceneChange::Parts { changed, .. } = update.change else {
        panic!("substitution should redraw the target");
    };
    assert!(changed.contains(&target_index), "{changed:?}");
    let part = cache.scene.parts[target_index];
    let DrawShape::File(new_hash) = part.shape else {
        panic!("substituted union should draw a local mesh");
    };
    assert_eq!(new_hash, source_hash);
    assert!(!cache.scene.meshes.contains_key(&old_hash));
    assert_eq!(update.dropped, [old_hash]);
    let bytes = dm
        .runtime()
        .world()
        .dom
        .binary_property(target, "MeshData")
        .unwrap();
    let decoded = Mesh::decode(&bytes).unwrap();
    let mesh = cache
        .scene
        .meshes
        .get(&new_hash)
        .expect("new mesh in scene");
    assert_eq!(mesh.positions, decoded.positions);
    assert_eq!(mesh.indices, decoded.indices);
    let (lo, hi) = bounds(mesh);
    assert!((lo - Vec3::new(-2.0, -2.0, -2.0)).length() < 1e-4, "{lo}");
    assert!((hi - Vec3::new(3.0, 2.0, 2.0)).length() < 1e-4, "{hi}");
    assert!((volume(mesh) - 80.0).abs() < 1e-2, "{}", volume(mesh));
    assert_eq!(
        cache.scene.parts[source_index].shape,
        DrawShape::File(new_hash)
    );
}

#[test]
fn destroying_a_local_union_removes_and_drops_its_mesh() {
    let mut dm = scripted(MAKE_UNION);
    let union = named(&dm, "LocalUnion");
    let content = empty_content();
    let mut cache = SceneCache::for_data_model(&mut dm, &content, Vec3::ZERO);
    let index = *cache.index.get(&union).unwrap();
    let DrawShape::File(hash) = cache.scene.parts[index].shape else {
        panic!("union should draw a local mesh");
    };
    assert!(cache.scene.meshes.contains_key(&hash));

    dm.run_extra_script("workspace.LocalUnion:Destroy()")
        .unwrap();
    let update = cache.update(&mut dm, Vec3::ZERO);
    let SceneChange::Parts { changed, .. } = update.change else {
        panic!("destroy should change the scene");
    };
    assert!(changed.contains(&index), "{changed:?}");
    assert!(!cache.index.contains_key(&union));
    assert_eq!(cache.scene.parts[index].transparency, 1.0);
    assert!(!cache.scene.meshes.contains_key(&hash));
    assert_eq!(update.dropped, [hash]);
}

#[test]
fn invalid_local_union_mesh_data_draws_nothing() {
    let dm = scripted(MAKE_UNION);
    let union = named(&dm, "LocalUnion");
    let valid = dm
        .runtime()
        .world()
        .dom
        .binary_property(union, "MeshData")
        .unwrap();

    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let candidates = [
        b"not a union mesh".to_vec(),
        b"CSGKf8a5e7d8f564986f0ae7e4bc02ef2ac4".to_vec(),
        valid[..valid.len() / 2].to_vec(),
        Vec::new(),
    ];
    let mut ids = Vec::new();
    for bytes in candidates {
        let part = dom.create_by_name("UnionOperation").unwrap();
        dom.set_property_by_name(
            part,
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(0.0, 20.0, 0.0))),
        )
        .unwrap();
        let size = Value::Vector3(Vector3::new(6.0, 6.0, 6.0));
        dom.set_property_by_name(part, "Size", size.clone())
            .unwrap();
        dom.set_property_by_name(part, "InitialSize", size).unwrap();
        dom.set_property_by_name(part, "MeshData", Value::BinaryString(bytes.into()))
            .unwrap();
        dom.set_parent(part, Some(workspace)).unwrap();
        ids.push(part);
    }
    let cache = SceneCache::new(&dom, Floors::default(), empty_content(), Vec3::ZERO);
    assert!(cache.scene.meshes.is_empty());
    for id in ids {
        let index = cache.index[&id];
        let part = &cache.scene.parts[index];
        assert_eq!(part.transparency, 1.0);
        assert!(!matches!(part.shape, DrawShape::File(_)));
    }
}

#[test]
fn corrupting_local_union_mesh_data_invalidates_the_old_mesh() {
    let mut dm = scripted(MAKE_UNION);
    let union = named(&dm, "LocalUnion");
    let valid = dm
        .runtime()
        .world()
        .dom
        .binary_property(union, "MeshData")
        .unwrap();
    let content = empty_content();
    let mut cache = SceneCache::for_data_model(&mut dm, &content, Vec3::ZERO);
    let index = *cache.index.get(&union).unwrap();
    let DrawShape::File(hash) = cache.scene.parts[index].shape else {
        panic!("valid union should draw a local mesh");
    };
    {
        let mut world = dm.runtime().world_mut();
        world
            .dom
            .set_property_by_name(
                union,
                "MeshData",
                Value::BinaryString(valid[..valid.len() / 2].to_vec().into()),
            )
            .unwrap();
    }
    let update = cache.update(&mut dm, Vec3::ZERO);
    assert_eq!(cache.scene.parts[index].transparency, 1.0);
    assert!(!cache.scene.meshes.contains_key(&hash));
    assert!(update.dropped.contains(&hash), "{:?}", update.dropped);
}

#[test]
fn local_union_mesh_data2_shared_string_is_drawn() {
    let dm = scripted(MAKE_UNION);
    let union = named(&dm, "LocalUnion");
    let bytes = dm
        .runtime()
        .world()
        .dom
        .binary_property(union, "MeshData")
        .unwrap();

    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let part = dom.create_by_name("UnionOperation").unwrap();
    dom.set_property_by_name(
        part,
        "CFrame",
        Value::CFrame(CFrame::from_position(Vec3::new(0.0, 20.0, 0.0))),
    )
    .unwrap();
    let size = Value::Vector3(Vector3::new(6.0, 6.0, 6.0));
    dom.set_property_by_name(part, "Size", size.clone())
        .unwrap();
    dom.set_property_by_name(part, "InitialSize", size).unwrap();
    dom.set_property_by_name(
        part,
        "MeshData2",
        Value::SharedString(SharedString::new(bytes)),
    )
    .unwrap();
    dom.set_parent(part, Some(workspace)).unwrap();
    let cache = SceneCache::new(&dom, Floors::default(), empty_content(), Vec3::ZERO);
    let index = cache.index[&part];
    let DrawShape::File(hash) = cache.scene.parts[index].shape else {
        panic!("MeshData2 should draw a local mesh");
    };
    assert_eq!(cache.scene.parts[index].transparency, 0.0);
    assert!(cache.scene.meshes.contains_key(&hash));
}

#[test]
fn local_union_mesh_hash_is_content_hash() {
    let dm = scripted(MAKE_UNION);
    let union = named(&dm, "LocalUnion");
    let bytes = dm
        .runtime()
        .world()
        .dom
        .binary_property(union, "MeshData")
        .unwrap();
    let cache = SceneCache::new(
        &dm.runtime().world().dom,
        Floors::default(),
        empty_content(),
        Vec3::ZERO,
    );
    let index = cache.index[&union];
    let DrawShape::File(hash) = cache.scene.parts[index].shape else {
        panic!("expected local mesh");
    };
    assert_eq!(hash, MeshHash(*blake3::hash(&bytes).as_bytes()));
}

const MAKE_GENERATED: &str = r#"
local gs = game:GetService("GeometryService")
local function red()
    local part = Instance.new("Part")
    part.Anchored = true
    part.Size = Vector3.new(4, 4, 4)
    part.Color = Color3.new(1, 0, 0)
    part.Material = Enum.Material.Neon
    return part
end
local control = red()
control.Name = "Control"
control.Position = Vector3.new(-20, 0, 0)
control.Parent = workspace
local piece = gs:FragmentAsync(red(), {Vector3.new(-1, 0, 0), Vector3.new(1, 0, 0)})[1].Instance
piece.Name = "Fragment"
piece.Anchored = true
piece.Parent = workspace
local swept = gs:SweepPartAsync(red(), {CFrame.new(0, 0, 0), CFrame.new(4, 0, 0)})
swept.Name = "Sweep"
swept.Anchored = true
swept.CFrame = CFrame.new(20, 0, 0)
swept.Parent = workspace
"#;

fn red_at(renderer: &mut Renderer, x: f32) -> bool {
    let camera = Camera {
        fov_y: 20.0,
        ..Camera::look_at(Vec3::new(x, 0.0, 20.0), Vec3::new(x, 0.0, 0.0))
    };
    let pixels = renderer.render_to_image(64, 64, &camera).unwrap();
    let center = pixel(&pixels, 64, 32, 32);
    center[0] > 100 && center[0] > center[1] + 40 && center[0] > center[2] + 40
}

fn drawn_mesh(cache: &SceneCache, id: InstanceId) -> MeshHash {
    let part = cache.scene.parts[cache.index[&id]];
    let DrawShape::File(hash) = part.shape else {
        panic!(
            "a generated mesh should draw as a mesh, got {:?}",
            part.shape
        );
    };
    assert!(cache.scene.meshes.contains_key(&hash));
    hash
}

#[test]
fn fragment_and_sweep_results_are_drawn_replaced_and_unloaded() {
    let mut dm = scripted(MAKE_GENERATED);
    let fragment = named(&dm, "Fragment");
    let sweep = named(&dm, "Sweep");
    let content = empty_content();
    let mut cache = SceneCache::for_data_model(&mut dm, &content, Vec3::ZERO);
    let mut renderer = Renderer::headless().ok();
    if renderer.is_none() {
        let _ = writeln!(
            std::io::stderr(),
            "SKIPPED pixels: no GPU adapter, fragment and sweep pixels were not checked"
        );
    }
    if let Some(renderer) = &mut renderer {
        cache.show_all(renderer);
        renderer.finish_uploads();
        assert!(red_at(renderer, -20.0), "control part");
        assert!(red_at(renderer, -1.0), "fragment");
        assert!(!red_at(renderer, 1.5), "the other half of the fragment");
        assert!(red_at(renderer, 23.0), "sweep");
    }
    let fragment_mesh = drawn_mesh(&cache, fragment);
    let sweep_mesh = drawn_mesh(&cache, sweep);
    assert_ne!(fragment_mesh, sweep_mesh);

    dm.run_extra_script("workspace.Sweep:ApplyMesh(workspace.Fragment)")
        .unwrap();
    let update = cache.update(&mut dm, Vec3::ZERO);
    assert_eq!(drawn_mesh(&cache, sweep), fragment_mesh);
    assert_eq!(update.dropped, [sweep_mesh]);

    dm.run_extra_script("workspace.Fragment:Destroy()").unwrap();
    assert!(cache.update(&mut dm, Vec3::ZERO).dropped.is_empty());
    dm.run_extra_script("workspace.Sweep:Destroy()").unwrap();
    let update = cache.update(&mut dm, Vec3::ZERO);
    assert_eq!(update.dropped, [fragment_mesh]);
    assert!(!cache.scene.meshes.contains_key(&fragment_mesh));
}
