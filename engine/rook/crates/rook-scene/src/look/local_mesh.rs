use super::*;
use rook_content::decode::mesh::Mesh;

#[derive(Debug, Default)]
pub(crate) struct LocalMeshes {
    parts: FxHashMap<InstanceId, MeshHash>,
    refs: FxHashMap<MeshHash, usize>,
    meshes: FxHashMap<MeshHash, Arc<Mesh>>,
    owned: FxHashSet<MeshHash>,
    dropped: Vec<MeshHash>,
}

impl LocalMeshes {
    fn release(&mut self, scene: &mut Scene, part: InstanceId) {
        let Some(hash) = self.parts.remove(&part) else {
            return;
        };
        let Some(refs) = self.refs.get_mut(&hash) else {
            return;
        };
        *refs -= 1;
        if *refs > 0 {
            return;
        }
        self.refs.remove(&hash);
        self.meshes.remove(&hash);
        if self.owned.remove(&hash) && scene.meshes.remove(&hash).is_some() {
            self.dropped.retain(|&dropped| dropped != hash);
            self.dropped.push(hash);
        }
    }

    fn assign(&mut self, scene: &mut Scene, part: InstanceId, hash: MeshHash, mesh: Arc<Mesh>) {
        if self.parts.get(&part) == Some(&hash) {
            return;
        }
        self.release(scene, part);
        let refs = self.refs.get(&hash).copied().unwrap_or(0);
        if refs == 0 {
            match scene.meshes.entry(hash) {
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(mesh.clone());
                    self.owned.insert(hash);
                }
                std::collections::hash_map::Entry::Occupied(_) => {
                    self.owned.remove(&hash);
                }
            }
            self.meshes.insert(hash, mesh);
            self.dropped.retain(|&dropped| dropped != hash);
        }
        *self.refs.entry(hash).or_insert(0) += 1;
        self.parts.insert(part, hash);
    }
}

fn drawable(mesh: &Mesh) -> bool {
    let count = mesh.positions.len();
    count > 0
        && mesh.indices.len() >= 3
        && mesh.normals.len() == count
        && mesh.uvs.len() == count
        && (mesh.colors.is_empty() || mesh.colors.len() == count)
        && (mesh.faces.is_empty() || mesh.faces.len() == count)
        && mesh.positions.iter().flatten().all(|v| v.is_finite())
        && mesh.normals.iter().flatten().all(|v| v.is_finite())
        && mesh.uvs.iter().flatten().all(|v| v.is_finite())
}

impl SceneCache {
    pub(super) fn use_local_mesh(&mut self, dom: &Dom, part: InstanceId) -> Option<MeshHash> {
        for name in ["MeshData", "MeshData2"] {
            let Some(bytes) = dom.binary_property(part, name) else {
                continue;
            };
            if bytes.is_empty() {
                continue;
            }
            let hash = MeshHash(*blake3::hash(&bytes).as_bytes());
            if self.local_meshes.parts.get(&part) == Some(&hash) {
                self.shown.remove(&part);
                return Some(hash);
            }
            let mesh = if let Some(mesh) = self.local_meshes.meshes.get(&hash) {
                mesh.clone()
            } else {
                let Ok(mesh) = Mesh::decode(&bytes) else {
                    continue;
                };
                if !drawable(&mesh) {
                    continue;
                }
                Arc::new(mesh)
            };
            self.local_meshes.assign(&mut self.scene, part, hash, mesh);
            self.shown.remove(&part);
            return Some(hash);
        }
        self.local_meshes.release(&mut self.scene, part);
        None
    }

    pub(crate) fn clear_local_mesh(&mut self, part: InstanceId) {
        self.local_meshes.release(&mut self.scene, part);
    }

    pub(super) fn keep_local_mesh(&mut self, part: InstanceId, shape: DrawShape) {
        if let Some(&hash) = self.local_meshes.parts.get(&part)
            && shape != DrawShape::File(hash)
        {
            self.local_meshes.release(&mut self.scene, part);
        }
    }

    pub(crate) fn retain_local_meshes(&mut self) {
        let stale: Vec<InstanceId> = self
            .local_meshes
            .parts
            .keys()
            .copied()
            .filter(|id| !self.index.contains_key(id))
            .collect();
        for id in stale {
            self.local_meshes.release(&mut self.scene, id);
        }
    }

    pub(crate) fn take_dropped_local_meshes(&mut self) -> Vec<MeshHash> {
        std::mem::take(&mut self.local_meshes.dropped)
    }
}
