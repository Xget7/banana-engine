#![expect(
    clippy::disallowed_methods,
    reason = "the test makes and removes its own cache folder"
)]

use std::path::PathBuf;
use std::sync::Mutex;

use rook_content::resolver::cache::Cache;
use rook_content::{Config, Failure, FailureKind};
use rook_types::{MeshType, Value, Vector3};
use tracing::field::{Field, Visit};

use super::*;

const TRIANGLE: &str =
    "version 1.00\n1\n[2,0,0][0,1,0][0,0,0][0,2,0][0,1,0][0,0,0][0,0,2][0,1,0][0,0,0]\n";
const HERE: u64 = 1;
const REFUSED: u64 = 2;
const MISSING: u64 = 3;
const DAMAGED: u64 = 4;
const NOT_A_MESH: u64 = 5;
const NEVER_CACHED: u64 = 6;
const GONE: [u64; 5] = [REFUSED, MISSING, DAMAGED, NOT_A_MESH, NEVER_CACHED];

fn warm_cache(name: &str) -> (PathBuf, Arc<Resolver>) {
    let dir = std::env::temp_dir()
        .join("rook-scene-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = Cache::open(&dir).unwrap();
    let key = |id: u64| format!("asset-{id}");
    cache.put(&key(HERE), TRIANGLE.as_bytes(), "u").unwrap();
    cache.put(&key(NOT_A_MESH), b"not a mesh", "u").unwrap();
    for (id, kind, message) in [
        (REFUSED, FailureKind::Forbidden, "not yours"),
        (MISSING, FailureKind::NotFound, "no such asset"),
    ] {
        let failure = Failure::new(kind, message);
        cache.put_failure(&key(id), &failure).unwrap();
    }
    let blob = cache.put(&key(DAMAGED), b"a whole mesh", "u").unwrap();
    std::fs::write(blob, b"a whole").unwrap();
    let mut config = Config::empty();
    config.cache_dir = Some(dir.clone());
    (dir, Arc::new(Resolver::new(config)))
}

struct Place {
    dom: Dom,
    mesh_parts: Vec<(u64, InstanceId)>,
    file_meshes: Vec<(u64, InstanceId)>,
}

fn place() -> Place {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let mut make = |id: u64, class: &str| {
        let part = dom.create_by_name(class).unwrap();
        dom.set_name(part, format!("{class}{id}")).unwrap();
        let size = Value::Vector3(Vector3::new(4.0, 2.0, 6.0));
        dom.set_property_by_name(part, "Size", size).unwrap();
        let mut holder = part;
        if class == "Part" {
            holder = dom.create_by_name("SpecialMesh").unwrap();
            let kind = Value::Enum(MeshType::FileMesh as u32);
            dom.set_property_by_name(holder, "MeshType", kind).unwrap();
            dom.set_parent(holder, Some(part)).unwrap();
        }
        let url = rook_types::Content::from_uri(format!("rbxassetid://{id}"));
        dom.set_property_by_name(holder, "MeshContent", Value::Content(url))
            .unwrap();
        dom.set_parent(part, Some(workspace)).unwrap();
        (id, part)
    };
    let ids = [HERE].into_iter().chain(GONE);
    let mesh_parts = ids.clone().map(|id| make(id, "MeshPart")).collect();
    let file_meshes = ids.map(|id| make(id, "Part")).collect();
    Place {
        dom,
        mesh_parts,
        file_meshes,
    }
}

#[test]
fn a_mesh_that_cant_be_had_offline_draws_nothing_and_leaves_the_rest() {
    let (dir, content) = warm_cache("offline-meshes");
    let place = place();
    let mut cache = SceneCache::new(&place.dom, Floors::default(), content, Vec3::ZERO);
    cache.poll_files(&place.dom, true);
    for (id, part) in place.mesh_parts.iter().chain(&place.file_meshes) {
        let drawn = cache.part(&place.dom, *part).unwrap().part;
        let is_mesh = matches!(drawn.shape, DrawShape::File(_));
        if *id == HERE {
            assert!(is_mesh && drawn.transparency == 0.0, "{drawn:?}");
        } else {
            assert!(!is_mesh && drawn.transparency == 1.0, "{id}: {drawn:?}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[derive(Default)]
struct Said(Mutex<Vec<(tracing::Level, String)>>);

struct Listener(Arc<Said>);

struct Message(String);

impl Visit for Message {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        }
    }
}

impl tracing::Subscriber for Listener {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        metadata.target() == "content"
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        let mut message = Message(String::new());
        event.record(&mut message);
        let level = *event.metadata().level();
        self.0.0.lock().unwrap().push((level, message.0));
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}

#[test]
fn the_report_names_what_a_place_cant_find_offline_and_why() {
    let (dir, content) = warm_cache("offline-report");
    let place = place();
    let said = Arc::new(Said::default());
    let keeps_events_on_for_every_thread = tracing::Dispatch::new(Listener(Arc::default()));
    tracing::subscriber::with_default(Listener(said.clone()), || {
        let mut cache = SceneCache::new(&place.dom, Floors::default(), content, Vec3::ZERO);
        cache.poll_files(&place.dom, true);
    });
    drop(keeps_events_on_for_every_thread);
    let said = said.0.lock().unwrap();
    let at = |level| -> Vec<&str> {
        let lines = said.iter().filter(|(l, _)| *l == level);
        lines.map(|(_, line)| line.as_str()).collect()
    };
    let mut errors = at(tracing::Level::ERROR);
    errors.retain(|line| line.starts_with("Mesh"));
    errors.sort_unstable();
    assert_eq!(
        errors,
        [
            "Mesh \"rbxassetid://2\" failed to load in \"Workspace.MeshPart2\": not yours",
            "Mesh \"rbxassetid://3\" failed to load in \"Workspace.MeshPart3\": no such asset",
        ]
    );
    assert_eq!(
        at(tracing::Level::WARN),
        ["10 meshes and 6 sky images didn't load (--verbose for details)"]
    );
    let summary = at(tracing::Level::INFO).join("\n");
    for cause in [
        "2 meshes (1 file): not yours (forbidden)",
        "2 meshes (1 file): no such asset (not-found)",
        "2 meshes (1 file): the cached copy was damaged, and asset delivery is off (offline)",
        "2 meshes (1 file): not cached, and asset delivery is off (offline)",
        "(invalid)",
    ] {
        assert!(summary.contains(cause), "{cause}: {summary}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
