use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use rustc_hash::FxHashSet;

use crate::{Dom, EditableMesh};
use rook_types::Value;

pub const GENERATED_CONTENT_PREFIX: &str = "rbxrookgenerated://";

static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct GeneratedMesh(Arc<EditableMesh>);

impl PartialEq for GeneratedMesh {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

pub fn generated_content_id(uri: &str) -> Option<u64> {
    uri.strip_prefix(GENERATED_CONTENT_PREFIX)?.parse().ok()
}

impl Dom {
    pub fn store_generated_mesh(&mut self, mesh: EditableMesh) -> u64 {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        self.generated_meshes
            .insert(id, GeneratedMesh(Arc::new(mesh)));
        id
    }

    pub fn keep_generated_mesh(&mut self, id: u64, mesh: GeneratedMesh) {
        self.generated_meshes.insert(id, mesh);
    }

    pub fn generated_mesh(&self, id: u64) -> Option<&EditableMesh> {
        self.generated_meshes.get(&id).map(|mesh| &*mesh.0)
    }

    pub fn shared_generated_mesh(&self, id: u64) -> Option<GeneratedMesh> {
        self.generated_meshes.get(&id).cloned()
    }

    pub fn has_generated_meshes(&self) -> bool {
        !self.generated_meshes.is_empty()
    }

    pub fn release_generated_meshes(&mut self, ids: &mut FxHashSet<u64>) {
        let Some(key) = self
            .db
            .class_by_name("MeshPart")
            .and_then(|class| self.db.find_property(class.id, "MeshContent"))
            .map(|property| property.id)
        else {
            return;
        };
        let used: FxHashSet<u64> = self
            .instances
            .values()
            .filter(|instance| !instance.destroyed)
            .filter_map(|instance| match instance.properties.get(key)? {
                Value::Content(content) => generated_content_id(content.as_uri()?),
                _ => None,
            })
            .filter(|id| ids.contains(id))
            .collect();
        for id in ids.iter().filter(|id| !used.contains(id)) {
            self.generated_meshes.remove(id);
        }
        *ids = used;
    }
}
