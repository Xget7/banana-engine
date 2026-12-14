use super::*;
use rook_render::Camera;
use rook_types::{Content, InstanceRef, Value, Vector3};
use std::time::Instant;

fn asset(id: u64) -> ContentRef {
    ContentRef::Asset { id, version: None }
}

fn mesh(dom: &mut Dom, id: u64, position: Vec3) -> InstanceId {
    let workspace = dom.get_service("Workspace").unwrap();
    let part = dom.create_by_name("MeshPart").unwrap();
    dom.set_parent(part, Some(workspace)).unwrap();
    let url = Content::from_uri(format!("rbxassetid://{id}"));
    for (name, value) in [
        ("MeshContent", Value::Content(url)),
        ("InitialSize", Value::Vector3(Vector3::new(1., 1., 1.))),
        ("Size", Value::Vector3(Vector3::new(2., 2., 2.))),
        ("CFrame", Value::CFrame(CFrame::from_position(position))),
        ("Anchored", Value::Bool(true)),
    ] {
        dom.set_property_by_name(part, name, value).unwrap();
    }
    part
}

fn cache(dom: &Dom) -> SceneCache {
    let resolver = Arc::new(Resolver::new(rook_content::Config::empty()));
    SceneCache::new(dom, Floors::default(), resolver, Vec3::ZERO)
}

fn started(cache: &SceneCache, id: u64) -> bool {
    cache.files.started(&(asset(id), Want::Mesh))
}

#[test]
fn view_rotation_movement_and_shared_meshes_promote_real_tickets() {
    let mut dom = Dom::new();
    let back = Vec3::Z * 4096.;
    mesh(&mut dom, 1, back);
    mesh(&mut dom, 2, -back);
    let moving = mesh(&mut dom, 3, back);
    let shared = mesh(&mut dom, 4, back);
    mesh(&mut dom, 4, Vec3::ZERO);
    let mut cache = cache(&dom);
    assert!(started(&cache, 4));
    assert!(cache.waiting[&(asset(4), Want::Mesh)].contains(&shared));
    cache.set_view(&Camera::look_at(Vec3::ZERO, -back), 640, 480);
    cache.request_regions(false);
    assert!(!started(&cache, 1) && started(&cache, 2) && !started(&cache, 3));
    dom.set_property_by_name(moving, "CFrame", Value::CFrame(CFrame::IDENTITY))
        .unwrap();
    let mut changes = RenderChanges::default();
    changes.moved.insert(moving);
    cache.apply(&dom, &changes);
    assert!(started(&cache, 3));
    cache.set_view(&Camera::look_at(Vec3::ZERO, back), 640, 480);
    cache.request_regions(false);
    assert!(started(&cache, 1));
    cache.poll_files(&dom, true);
    assert!(cache.deferred.parts.is_empty() && cache.waiting.is_empty());
}

#[test]
fn removed_parts_do_not_fetch_and_reset_or_unavailable_view_fall_back() {
    let mut dom = Dom::new();
    let far = Vec3::X * 4096.;
    let removed = mesh(&mut dom, 1, far);
    mesh(&mut dom, 2, far);
    let mut cache = cache(&dom);
    dom.set_parent(removed, None).unwrap();
    let mut changes = RenderChanges::default();
    changes.placed.insert(removed);
    cache.apply(&dom, &changes);
    assert!(!cache.waiting.contains_key(&(asset(1), Want::Mesh)));
    cache.rebuild(&dom);
    assert_eq!(cache.deferred.parts.len(), 1);
    cache.request_regions(false);
    assert!(!started(&cache, 1) && started(&cache, 2));
    mesh(&mut dom, 3, far);
    cache.rebuild(&dom);
    cache.set_view(&Camera::look_at(Vec3::ZERO, -far), 320, 240);
    cache.request_regions(false);
    assert!(!started(&cache, 3));
    cache.request_regions(true);
    assert!(started(&cache, 3));
}

#[test]
fn off_camera_casters_and_remote_light_volume_still_request_geometry() {
    let mut camera = Camera::look_at(Vec3::ZERO, Vec3::NEG_Z);
    let focus = Vec3::X * 5000.;
    camera.focus = Some(focus);
    let mut light = Lighting {
        sun_direction: Vec3::new(0., 0.1, 1.).normalize(),
        global_shadows: true,
        prioritize_quality: true,
        ..Default::default()
    };
    let tower = Vec3::Z * 150.;
    let demand = camera.geometry_demand(1., &light);
    assert!(demand(tower, tower + 1.));
    assert!(demand(focus, focus + 1.));
    light.global_shadows = false;
    assert!(!camera.geometry_demand(1., &light)(tower, tower + 1.));
}

#[test]
fn moving_character_viewport_or_unbounded_mesh_bypasses_deferral() {
    let mut dom = Dom::new();
    let far = Vec3::Z * 8192.;
    let dynamic = mesh(&mut dom, 1, far);
    dom.set_property_by_name(dynamic, "Anchored", Value::Bool(false))
        .unwrap();
    let head = mesh(&mut dom, 2, far);
    dom.set_name(head, "Head".into()).unwrap();
    let preview = mesh(&mut dom, 3, far);
    let viewport = dom.create_by_name("ViewportFrame").unwrap();
    let gui = dom.get_service("StarterGui").unwrap();
    dom.set_parent(viewport, Some(gui)).unwrap();
    dom.set_parent(preview, Some(viewport)).unwrap();
    let huge = mesh(&mut dom, 4, far);
    dom.set_property_by_name(huge, "Size", Value::Vector3(Vector3::new(512., 1., 1.)))
        .unwrap();
    let unknown = mesh(&mut dom, 5, far);
    dom.set_property_by_name(
        unknown,
        "InitialSize",
        Value::Vector3(Vector3::new(0., 0., 0.)),
    )
    .unwrap();
    let cache = cache(&dom);
    assert!(cache.deferred.parts.is_empty());
    assert!((1..=5).all(|id| started(&cache, id)));
}

#[test]
fn sparse_world_has_bounded_scans_and_coalesces_shared_references() {
    let mut pending = Deferred::default();
    let key = |i| InstanceId::from_ref(InstanceRef(i));
    for i in 1..=MAX_GROUPS {
        let position = Vec3::Z * (i as f32 * CELL + 5000.);
        assert!(pending.insert(key(i as u64), position, asset(11)));
    }
    assert!(!pending.insert(key(5000), Vec3::X * 4096., asset(12)));
    let asked = pending.demand(Vec3::ZERO, |_, _| true);
    assert_eq!(asked.len(), 1);
    assert_eq!(pending.groups, 0);
}

#[test]
#[ignore = "manual CPU measurement of grouped demand, no disk or GPU"]
fn large_deferred_scene() {
    const PARTS: u64 = 100_000;
    let mut pending = Deferred::default();
    let begin = Instant::now();
    for i in 0..PARTS {
        let cell = i % 4096;
        let at = Vec3::new(
            (cell % 64) as f32 * CELL,
            0.,
            4096. + (cell / 64) as f32 * CELL,
        );
        assert!(pending.insert(
            InstanceId::from_ref(InstanceRef(i + 1)),
            at,
            asset(cell + 1)
        ));
    }
    let build = begin.elapsed();
    assert_eq!(pending.parts.len(), PARTS as usize);
    assert_eq!(pending.cells.len(), 4096);
    let camera = Camera::look_at(Vec3::ZERO, Vec3::NEG_Z);
    let view = camera.geometry_demand(1.5, &Lighting::default());
    let begin = Instant::now();
    for _ in 0..500 {
        assert!(pending.demand(Vec3::ZERO, &view).is_empty());
    }
    let scan = begin.elapsed() / 500;
    let begin = Instant::now();
    let requested = pending.demand(Vec3::ZERO, |_, _| true);
    assert_eq!(requested.len(), 4096);
    eprintln!(
        "{PARTS} parts in 4096 cells: group {build:?}, mean scan {scan:?}, drain {:?}",
        begin.elapsed()
    );
}

/// Count distinct mesh requests before any scripts, transfers or asset
/// arrivals. Use the saved camera and an offline resolver, even if the
/// normal player has permission to fetch from the network.
#[test]
#[ignore = "set WORLD to a local place for an offline demand census"]
fn saved_view_geometry_demand() {
    let Some(path) = std::env::var_os("WORLD") else {
        return;
    };
    let content = Arc::new(Resolver::new(rook_content::Config::empty()));
    let options = rook_engine::Options {
        content: Some(content.clone()),
        ..Default::default()
    };
    let bytes = rook_platform::get().files.read(path.as_ref()).unwrap();
    let mut dm = rook_engine::DataModel::load_place(&bytes, &options).unwrap();
    let camera = initial_camera(rook_engine::SavedCamera::read(&dm));
    let mut cache = SceneCache::for_data_model(&mut dm, &content, camera.position);
    cache.set_view(&camera, 1280, 812);
    let meshes: Vec<_> = cache
        .waiting
        .keys()
        .filter(|(_, want)| *want == Want::Mesh)
        .cloned()
        .collect();
    let count = |cache: &SceneCache| meshes.iter().filter(|key| cache.files.started(key)).count();
    let immediate = count(&cache);
    let cells = cache.deferred.cells.len();
    let groups = cache.deferred.groups;
    cache.request_regions(false);
    let visible = count(&cache);
    cache.request_regions(true);
    assert_eq!(count(&cache), meshes.len());
    eprintln!(
        "{} mesh files, {immediate} immediate, {groups} groups in {cells} cells, {visible} needed after view, {} deferred",
        meshes.len(),
        meshes.len() - visible
    );
}
