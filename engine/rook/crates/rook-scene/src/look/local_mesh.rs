use super::*;
use rook_content::decode::mesh::Mesh;
use rook_dom::OpaqueContent;

#[derive(Debug, Default)]
pub(crate) struct LocalMeshes {
    parts: FxHashMap<InstanceId, MeshHash>,
    refs: FxHashMap<MeshHash, usize>,
    meshes: FxHashMap<MeshHash, Arc<Mesh>>,
    held: FxHashMap<(bool, u64), MeshHash>,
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
        self.held.retain(|_, &mut built| built != hash);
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

fn held_mesh(dom: &Dom, (generated, id): (bool, u64)) -> Option<Mesh> {
    let source = if generated {
        dom.generated_mesh(id)?
    } else {
        match dom.opaque_content(id)? {
            OpaqueContent::Mesh(mesh) => mesh,
            OpaqueContent::Image(_) => return None,
        }
    };
    let mut mesh = Mesh::default();
    for triangle in source.triangles() {
        for i in 0..3 {
            mesh.indices.push(mesh.positions.len() as u32);
            mesh.positions.push(triangle.positions[i].to_array());
            mesh.normals.push(triangle.normals[i].to_array());
            mesh.uvs.push(triangle.uvs[i].to_array());
        }
    }
    drawable(&mesh).then_some(mesh)
}

fn geometry_hash(mesh: &Mesh) -> MeshHash {
    let mut hasher = blake3::Hasher::new();
    let values = mesh.positions.iter().chain(&mesh.normals).flatten();
    for value in values.chain(mesh.uvs.iter().flatten()) {
        hasher.update(&value.to_le_bytes());
    }
    MeshHash(*hasher.finalize().as_bytes())
}

impl SceneCache {
    pub(super) fn use_held_mesh(
        &mut self,
        dom: &Dom,
        part: InstanceId,
        url: &str,
    ) -> Option<MeshHash> {
        let id = match rook_dom::generated_content_id(url) {
            Some(id) => (true, id),
            None => (
                false,
                url.strip_prefix(rook_dom::OPAQUE_CONTENT_PREFIX)?
                    .parse()
                    .ok()?,
            ),
        };
        let built = self.local_meshes.held.get(&id).copied();
        let cached =
            built.and_then(|hash| Some((hash, self.local_meshes.meshes.get(&hash)?.clone())));
        let (hash, mesh) = match cached {
            Some(cached) => cached,
            None => {
                let mesh = held_mesh(dom, id)?;
                (geometry_hash(&mesh), Arc::new(mesh))
            }
        };
        self.local_meshes.assign(&mut self.scene, part, hash, mesh);
        self.local_meshes.held.insert(id, hash);
        self.shown.remove(&part);
        Some(hash)
    }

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
