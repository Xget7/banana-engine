//! Hold distant visual MeshParts outside the content queue until a cell
//! enters the view, lighting volume or shadow map. A deferred part joins
//! the normal waiters, so a shared file requested by any other part also
//! reaches it. Gameplay, physics and explicit preloads use other loaders.

use crate::*;
use glam::IVec3;

const CELL: f32 = 256.0;
// A cell can contain a rotated mesh anywhere inside it. Keep a second
// radius for prefetch and position error, and bypass larger meshes.
const MAX_RADIUS: f32 = 128.0;
const MARGIN: f32 = 2.0 * MAX_RADIUS;
const NEAR: f32 = 256.0;
// Fall back to ordinary scheduling on sparse or very large maps. The
// per-poll scan is bounded by unique (cell, asset) pairs, not part count.
const MAX_GROUPS: usize = 4096;
const MAX_PARTS: usize = 131_072;

#[derive(Debug, Default)]
pub(crate) struct Deferred {
    cells: FxHashMap<IVec3, FxHashMap<ContentRef, usize>>,
    parts: FxHashMap<InstanceId, (IVec3, ContentRef)>,
    groups: usize,
}

impl Deferred {
    fn insert(&mut self, id: InstanceId, position: Vec3, asset: ContentRef) -> bool {
        let cell = (position / CELL).floor().as_ivec3();
        if self.parts.len() >= MAX_PARTS {
            return false;
        }
        let new = !self
            .cells
            .get(&cell)
            .is_some_and(|files| files.contains_key(&asset));
        if new && self.groups >= MAX_GROUPS {
            return false;
        }
        self.groups += usize::from(new);
        *self
            .cells
            .entry(cell)
            .or_default()
            .entry(asset.clone())
            .or_default() += 1;
        self.parts.insert(id, (cell, asset));
        true
    }

    fn remove(&mut self, id: InstanceId) -> Option<ContentRef> {
        let (cell, asset) = self.parts.remove(&id)?;
        // The cell may have been requested already.
        if let Some(files) = self.cells.get_mut(&cell)
            && let Some(count) = files.get_mut(&asset)
        {
            *count -= 1;
            if *count == 0 {
                files.remove(&asset);
                self.groups -= 1;
            }
            if files.is_empty() {
                self.cells.remove(&cell);
            }
        }
        Some(asset)
    }

    fn demand(&mut self, eye: Vec3, sees: impl Fn(Vec3, Vec3) -> bool) -> Vec<(ContentRef, f32)> {
        let mut wanted = FxHashMap::<ContentRef, f32>::default();
        self.cells.retain(|cell, files| {
            let corner = cell.as_vec3() * CELL;
            let (min, max) = (corner - MARGIN, corner + CELL + MARGIN);
            let distance = (eye - eye.clamp(min, max)).length();
            if distance > NEAR && !sees(min, max) {
                return true;
            }
            self.groups -= files.len();
            for file in files.keys() {
                let d = wanted.entry(file.clone()).or_insert(distance);
                *d = d.min(distance);
            }
            false
        });
        wanted.into_iter().collect()
    }
}

impl SceneCache {
    /// Only the first file of a stationary Workspace MeshPart with authored
    /// dimensions can wait. SpecialMesh offsets, character parts, changes
    /// to an already shown mesh and ViewportFrames use normal scheduling.
    pub(crate) fn defer_mesh(
        &mut self,
        dom: &Dom,
        id: InstanceId,
        url: &str,
        size: Vec3,
        initial: Vec3,
    ) -> bool {
        let position = self.near;
        // Never scan a large model's whole sibling list for each part.
        let character_or_large_model = |m| {
            dom.class_name(m) == "Model"
                && (dom.children(m).len() > 64
                    || dom.find_first_child_of_class(m, "Humanoid").is_some())
        };
        if !position.is_finite()
            || position.abs().max_element() > 16_000_000.
            || position.distance(self.focus) <= NEAR
            || !size.is_finite()
            || size.min_element() <= 0.
            || size.length() > 2. * MAX_RADIUS
            || !initial.is_finite()
            || initial.min_element() <= 0.
            || self.shown.contains_key(&id)
            || dom.bool_property(id, "Anchored") != Some(true)
            || dom.name(id) == "Head"
            || dom.parent(id).is_some_and(character_or_large_model)
            || viewports::space(dom, id) != Some(Space::Workspace)
        {
            return false;
        }
        let Some(asset @ ContentRef::Asset { .. }) = ContentRef::parse(url) else {
            return false;
        };
        let key = (asset.clone(), Want::Mesh);
        if self.files.started(&key) || !self.deferred.insert(id, position, asset) {
            return false;
        }
        self.waiting.entry(key).or_default().insert(id);
        true
    }

    pub(crate) fn forget_deferred(&mut self, id: InstanceId) {
        if let Some(asset) = self.deferred.remove(id) {
            let key = (asset, Want::Mesh);
            if let Some(parts) = self.waiting.get_mut(&key) {
                parts.remove(&id);
                if parts.is_empty() {
                    self.waiting.remove(&key);
                }
            }
        }
    }

    pub(crate) fn clear_deferred(&mut self) {
        for id in self.deferred.parts.keys().copied().collect::<Vec<_>>() {
            self.forget_deferred(id);
        }
    }

    /// An authored static part moved. Request it now even if the camera
    /// never moves. Its waiter is already registered.
    pub(crate) fn request_moved_mesh(&mut self, id: InstanceId, position: Vec3) {
        if let Some(asset) = self.deferred.remove(id) {
            self.files
                .state(&asset, Want::Mesh, position.distance(self.focus));
        }
    }

    pub(crate) fn request_regions(&mut self, wait: bool) {
        if self.deferred.cells.is_empty() {
            return;
        }
        let view = self.view.filter(|v| {
            !wait
                && v.camera.position == self.focus
                && v.camera.rotation.is_finite()
                && v.camera.focus().is_finite()
                && v.camera.fov_y > 0.
                && v.camera.fov_y < 180.
        });
        // A synchronous load, or a missing / stale view, requests all.
        let sees = view.map(|v| {
            v.camera
                .geometry_demand(v.width as f32 / v.height as f32, &self.scene.lighting)
        });
        for (asset, distance) in self.deferred.demand(self.focus, |min, max| {
            sees.as_ref().is_none_or(|f| f(min, max))
        }) {
            self.files.state(&asset, Want::Mesh, distance);
        }
    }
}

#[cfg(test)]
mod tests;
