use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use glam::Vec3;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{Dom, EditableMesh, InstanceId};
use rook_reflection::PropertyId;
use rook_types::Value;

pub const GENERATED_CONTENT_PREFIX: &str = "rbxrookgenerated://";

static NEXT: AtomicU64 = AtomicU64::new(1);

const SPARE_MESHES: usize = 64;
const SPARE_FACES: usize = 200_000;
const INSTANCES_PER_SPARE: usize = 64;
const STEP_FACES: usize = 1_000;

#[derive(Debug, Default)]
pub(crate) struct Generation {
    faces: FxHashMap<u64, usize>,
    fresh: usize,
    fresh_faces: usize,
    live: usize,
    live_faces: usize,
    retired: Vec<GeneratedMesh>,
}

impl Generation {
    fn due(&self, instances: usize) -> bool {
        let meshes = SPARE_MESHES
            .max(self.live)
            .max(instances / INSTANCES_PER_SPARE);
        self.fresh >= meshes || self.fresh_faces >= SPARE_FACES.max(self.live_faces)
    }

    fn free_some(&mut self, faces: usize) {
        let (mut meshes, mut freed) = (0, 0);
        while let Some(mesh) = self.retired.pop() {
            meshes += 1;
            freed += mesh.mesh.face_count();
            if freed >= faces && (meshes >= 2 || freed > STEP_FACES) {
                break;
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct GeneratedMesh {
    mesh: Arc<EditableMesh>,
    whole: Vec3,
}

impl PartialEq for GeneratedMesh {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.mesh, &other.mesh)
    }
}

pub fn generated_content_id(uri: &str) -> Option<u64> {
    uri.strip_prefix(GENERATED_CONTENT_PREFIX)?.parse().ok()
}

fn named(value: &Value) -> Option<u64> {
    match value {
        Value::Content(content) => generated_content_id(content.as_uri()?),
        _ => None,
    }
}

impl Dom {
    pub fn store_generated_mesh(&mut self, mesh: EditableMesh) -> u64 {
        self.store_fragment_mesh(mesh, Vec3::ONE)
    }

    pub fn store_fragment_mesh(&mut self, mesh: EditableMesh, whole: Vec3) -> u64 {
        if self.generation.due(self.instances.len()) {
            self.retire_generated_meshes();
        }
        let mut id = NEXT.fetch_add(1, Ordering::Relaxed);
        while self.generated_meshes.contains_key(&id) {
            id = NEXT.fetch_add(1, Ordering::Relaxed);
        }
        let faces = mesh.face_count();
        self.generation.free_some(faces);
        self.generation.faces.insert(id, faces);
        self.generation.fresh += 1;
        self.generation.fresh_faces += faces;
        let mesh = Arc::new(mesh);
        self.generated_meshes
            .insert(id, GeneratedMesh { mesh, whole });
        id
    }

    pub fn keep_generated_mesh(&mut self, id: u64, mesh: GeneratedMesh) {
        self.generated_meshes.insert(id, mesh);
    }

    pub fn generated_mesh(&self, id: u64) -> Option<&EditableMesh> {
        self.generated_meshes.get(&id).map(|held| &*held.mesh)
    }

    pub fn fragmented_size(&self, id: u64) -> Option<Vec3> {
        self.generated_meshes.get(&id).map(|held| held.whole)
    }

    pub fn shared_generated_mesh(&self, id: u64) -> Option<GeneratedMesh> {
        self.generated_meshes.get(&id).cloned()
    }

    pub fn has_generated_meshes(&self) -> bool {
        !self.generated_meshes.is_empty()
    }

    pub fn generated_mesh_count(&self) -> usize {
        self.generated_meshes.len() + self.generation.retired.len()
    }

    pub fn sweep_generated_meshes(&mut self) {
        self.retire_generated_meshes();
        self.generation.retired = Vec::new();
    }

    fn retire_generated_meshes(&mut self) {
        let used: FxHashSet<u64> = match self.mesh_content_key() {
            Some(key) => (self.instances.values())
                .filter_map(|instance| named(instance.properties.get(key)?))
                .collect(),
            None => return,
        };
        let meshes = &mut self.generated_meshes;
        let generation = &mut self.generation;
        generation.faces.retain(|id, _| {
            let keep = used.contains(id);
            if !keep {
                generation.retired.extend(meshes.remove(id));
            }
            keep
        });
        generation.live = generation.faces.len();
        generation.live_faces = generation.faces.values().sum();
        generation.fresh = 0;
        generation.fresh_faces = 0;
    }

    pub fn mesh_content_key(&self) -> Option<PropertyId> {
        let class = self.db.class_by_name("MeshPart")?;
        let property = self.db.find_property(class.id, "MeshContent")?;
        Some(property.id)
    }

    pub fn release_generated_meshes(&mut self, ids: &mut FxHashSet<u64>) -> FxHashSet<InstanceId> {
        let mut used = FxHashSet::default();
        let mut holders = FxHashSet::default();
        let Some(key) = self.mesh_content_key() else {
            return holders;
        };
        for (holder, instance) in &self.instances {
            let id = instance.properties.get(key).and_then(named);
            if let Some(id) = id.filter(|id| ids.contains(id)) {
                used.insert(id);
                holders.insert(holder);
            }
        }
        for id in ids.iter().filter(|id| !used.contains(id)) {
            self.generated_meshes.remove(id);
        }
        *ids = used;
        holders
    }
}
