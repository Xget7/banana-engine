//! Collision geometry saved in unions and MeshParts.
//!
//! A union (`UnionOperation`, `NegateOperation`, `IntersectOperation`) or
//! MeshPart collides and is queried as the hulls Studio saved in its
//! `PhysicalConfigData` (or, in older files, `PhysicsData`), and weighs what
//! they do. With none or a block it is its box. Studio doesn't work them out
//! again from the mesh, and uses them whatever the part's `CollisionFidelity`
//! says or whether its mesh loads
//! (`docs/behavior/physics/collision-shapes.md`).
//!
//! The geometry is in the part's own space at its `InitialSize`, so it is
//! scaled as its drawn geometry is.

use std::cell::RefCell;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use rapier3d::prelude::*;
use rustc_hash::FxHashMap;

use glam::Vec3;
use rook_content::decode::mesh::union::physics;
use rook_dom::{Dom, InstanceId};
use rook_types::{Hull, SavedCollision, SavedMass, Value};

use super::split::{EXACT_PIECES, fewer};

/// Shapes kept for reuse, keyed by geometry and scale; cleared when it
/// grows past this (scripts resizing parts every frame).
const CACHE_LIMIT: usize = 4096;

/// A geometry (by address) at a scale (by bits).
type ShapeKey = (usize, [u32; 3]);

/// What identifies a blob: a shared one's hash, another's bytes.
type BlobKey = Arc<[u8]>;

/// A shape as [`Shared`] keeps it: the geometry it was built from, and
/// the shape, neither kept alive.
type WeakShape = (Weak<SavedCollision>, Option<Weak<dyn Shape>>);

#[derive(Default)]
pub(crate) struct SavedShapes {
    /// Geometry decoded so far, by its blob: copies of a part share it.
    /// Asking for a part's mass decodes too, from `&self`.
    decoded: RefCell<FxHashMap<BlobKey, Option<Arc<SavedCollision>>>>,
    /// Copies of a part share their geometry, so their shapes are built once
    /// per size. The `Arc` keeps the key's address from being reused.
    cache: FxHashMap<ShapeKey, (Arc<SavedCollision>, Option<SharedShape>)>,
    moving: FxHashMap<usize, (Arc<SavedCollision>, Arc<SavedCollision>)>,
}

/// The geometry and shapes of every simulation in the process. A session's
/// server and each of its clients simulate the same place, and working a
/// place's hulls into shapes is most of what starting a simulation of it
/// costs (a place of 135,000 parts with 3,850 such shapes: 0.4 s of 1.1 s),
/// so the second one takes the first one's. Nothing is kept alive here: an
/// entry lasts while a simulation uses what it points at.
#[derive(Default)]
struct Shared {
    decoded: FxHashMap<BlobKey, Weak<SavedCollision>>,
    /// The geometry's `Weak` keeps the key's address from being reused. No
    /// shape is a block, or geometry with nothing solid in it.
    shapes: FxHashMap<ShapeKey, WeakShape>,
    /// How many entries the two hold before the dead ones are dropped.
    sweep_at: usize,
}

impl Shared {
    fn get() -> MutexGuard<'static, Self> {
        static SHARED: OnceLock<Mutex<Shared>> = OnceLock::new();
        // The maps hold nothing half written: each change is one insert.
        SHARED
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn geometry(&self, key: &[u8]) -> Option<Arc<SavedCollision>> {
        self.decoded.get(key)?.upgrade()
    }

    /// The shape built for `key`, if a simulation still uses it: `Some(None)`
    /// for geometry known to make none.
    fn shape(&self, key: &ShapeKey) -> Option<Option<SharedShape>> {
        match &self.shapes.get(key)?.1 {
            Some(shape) => Some(Some(SharedShape(shape.upgrade()?))),
            None => Some(None),
        }
    }

    fn keep_geometry(&mut self, key: BlobKey, geometry: &Arc<SavedCollision>) {
        self.sweep();
        self.decoded.insert(key, Arc::downgrade(geometry));
    }

    fn keep_shape(
        &mut self,
        key: ShapeKey,
        geometry: &Arc<SavedCollision>,
        shape: Option<&SharedShape>,
    ) {
        self.sweep();
        let shape = shape.map(|s| Arc::downgrade(&s.0));
        self.shapes.insert(key, (Arc::downgrade(geometry), shape));
    }

    /// Drop what no simulation uses any more, once there is twice what
    /// the last sweep left: scripts resizing parts every frame, or a place
    /// that was closed.
    fn sweep(&mut self) {
        if self.decoded.len() + self.shapes.len() < self.sweep_at.max(CACHE_LIMIT) {
            return;
        }
        self.decoded
            .retain(|_, geometry| geometry.strong_count() > 0);
        self.shapes.retain(|_, (geometry, shape)| {
            geometry.strong_count() > 0 && shape.as_ref().is_none_or(|s| s.strong_count() > 0)
        });
        self.sweep_at = 2 * (self.decoded.len() + self.shapes.len());
    }
}

/// The saved blob of `property`, if it holds geometry or a block, with what
/// identifies it.
// A raw read: the blob is either of two value types, and a shared one is
// identified by its hash.
#[allow(clippy::disallowed_methods)]
fn blob(dom: &Dom, part: InstanceId, property: &str) -> Option<(Vec<u8>, Value)> {
    let value = dom.property_by_name(part, property)?;
    let key = match &value {
        Value::SharedString(s) => s.hash().as_bytes().to_vec(),
        Value::BinaryString(_) => bytes_of(&value).to_vec(),
        _ => return None,
    };
    physics::has_geometry(bytes_of(&value)).then_some((key, value))
}

fn bytes_of(value: &Value) -> &[u8] {
    match value {
        Value::SharedString(s) => s.data(),
        Value::BinaryString(b) => AsRef::<[u8]>::as_ref(b),
        _ => &[],
    }
}

/// The blob a part collides by, if any.
pub fn saved_blob(dom: &Dom, part: InstanceId) -> Option<Vec<u8>> {
    blob_of(dom, part).map(|(_, value)| bytes_of(&value).to_vec())
}

/// [`saved_blob`] and what identifies it. `PhysicalConfigData` comes first:
/// older files saved `PhysicsData` instead, and a file without
/// `PhysicalConfigData` reads as its default, a block.
fn blob_of(dom: &Dom, part: InstanceId) -> Option<(Vec<u8>, Value)> {
    if !dom.is_a(part, "TriangleMeshPart") {
        return None;
    }
    match blob(dom, part, "PhysicalConfigData") {
        Some(b) if physics::is_block(bytes_of(&b.1)) => blob(dom, part, "PhysicsData").or(Some(b)),
        other => other,
    }
}

impl SavedShapes {
    fn geometry(&self, dom: &Dom, part: InstanceId) -> Option<Arc<SavedCollision>> {
        let (key, value) = blob_of(dom, part)?;
        let mut decoded = self.decoded.borrow_mut();
        if let Some(known) = decoded.get(key.as_slice()) {
            return known.clone();
        }
        let key = BlobKey::from(key);
        let shared = Shared::get().geometry(&key);
        let geometry = shared.or_else(|| match physics::decode(bytes_of(&value)) {
            Ok(g) => {
                let g = Arc::new(g);
                Shared::get().keep_geometry(key.clone(), &g);
                Some(g)
            }
            Err(e) => {
                tracing::debug!(
                    target: "physics",
                    "{}: saved collision didn't decode: {e}",
                    dom.full_name(part)
                );
                None
            }
        });
        decoded.insert(key, geometry.clone());
        geometry
    }

    /// The shape `part` collides as, at `size`, if it has saved geometry;
    /// `None` leaves it its box.
    pub(crate) fn shape(
        &mut self,
        dom: &Dom,
        part: InstanceId,
        size: Vec3,
        moving: bool,
    ) -> Option<SharedShape> {
        let mut geometry = self.geometry(dom, part)?;
        if moving {
            geometry = self.moving(dom, part, geometry);
        }
        let scale = hull_scale(&geometry, size, initial_size(dom, part))?;
        let key = (
            Arc::as_ptr(&geometry) as usize,
            scale.to_array().map(f32::to_bits),
        );
        if self.cache.len() >= CACHE_LIMIT {
            self.cache.clear();
        }
        let (_, shape) = self.cache.entry(key).or_insert_with(|| {
            let shared = Shared::get().shape(&key);
            let shape = shared.unwrap_or_else(|| {
                let shape = build(&geometry, scale);
                Shared::get().keep_shape(key, &geometry, shape.as_ref());
                shape
            });
            (geometry.clone(), shape)
        });
        shape.clone()
    }

    fn moving(
        &mut self,
        dom: &Dom,
        part: InstanceId,
        geometry: Arc<SavedCollision>,
    ) -> Arc<SavedCollision> {
        if self.moving.len() >= CACHE_LIMIT {
            self.moving.clear();
        }
        let at = Arc::as_ptr(&geometry) as usize;
        let (_, coarsened) = self.moving.entry(at).or_insert_with(|| {
            let live = blob_of(dom, part).filter(|(_, v)| physics::is_live(bytes_of(v)));
            let coarsened = match live {
                Some((key, _)) => coarse(&key, &geometry),
                None => geometry.clone(),
            };
            (geometry, coarsened)
        });
        coarsened.clone()
    }

    pub(crate) fn has_hulls(&self, dom: &Dom, part: InstanceId) -> bool {
        self.geometry(dom, part)
            .is_some_and(|g| matches!(*g, SavedCollision::Hulls { .. }))
    }

    /// What `part` weighs per unit density at `size`, if not a box's share.
    /// A part saved without `InitialSize` is its box (observed) though it
    /// collides as its hulls.
    pub(crate) fn mass(&self, dom: &Dom, part: InstanceId, size: Vec3) -> Option<SavedMass> {
        let geometry = self.geometry(dom, part)?;
        let SavedCollision::Hulls { mass, .. } = geometry.as_ref() else {
            return None;
        };
        let initial = initial_size(dom, part);
        initial
            .cmpgt(Vec3::ZERO)
            .all()
            .then(|| mass.scaled(size / initial))
    }
}

fn initial_size(dom: &Dom, part: InstanceId) -> Vec3 {
    dom.vector3_property(part, "InitialSize")
        .unwrap_or(Vec3::ZERO)
}

const MOVING_PIECES: usize = 32;

fn coarse(key: &[u8], geometry: &Arc<SavedCollision>) -> Arc<SavedCollision> {
    let SavedCollision::Hulls { hulls, mass } = geometry.as_ref() else {
        return geometry.clone();
    };
    if hulls.len() <= EXACT_PIECES {
        return geometry.clone();
    }
    let key = BlobKey::from([b"moving".as_slice(), key].concat());
    if let Some(known) = Shared::get().geometry(&key) {
        return known;
    }
    let coarse = Arc::new(SavedCollision::Hulls {
        hulls: fewer(hulls.clone(), MOVING_PIECES),
        mass: *mass,
    });
    Shared::get().keep_geometry(key, &coarse);
    coarse
}

/// How far hulls stretch at `size`: from `InitialSize`, or from their own
/// bounds without one (observed in Studio 0.746).
fn hull_scale(geometry: &SavedCollision, size: Vec3, initial: Vec3) -> Option<Vec3> {
    let SavedCollision::Hulls { hulls, .. } = geometry else {
        return None;
    };
    if initial.cmpgt(Vec3::ZERO).all() {
        return Some(size / initial);
    }
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for p in hulls.iter().flat_map(|h| &h.positions) {
        low = low.min(Vec3::from_array(*p));
        high = high.max(Vec3::from_array(*p));
    }
    let bounds = high - low;
    bounds.cmpgt(Vec3::ZERO).all().then(|| size / bounds)
}

/// A hull's shape. Its saved faces make it directly; working the hull out
/// from its points took a 2,000-part place 2.8 s, and is left for hulls whose
/// faces don't close into one.
fn hull_shape(hull: &Hull, scale: Vec3) -> Option<SharedShape> {
    let points: Vec<Vector> = (hull.positions.iter())
        .map(|p| Vec3::from_array(*p) * scale)
        .collect();
    let faces = hull.indices.as_chunks::<3>().0;
    let in_range = faces.iter().flatten().all(|&i| (i as usize) < points.len());
    (in_range && !faces.is_empty())
        .then(|| SharedShape::convex_mesh(points.clone(), faces))
        .flatten()
        .or_else(|| SharedShape::convex_hull(&points))
}

/// Build a part's shape at `scale`. `None` for a block, or for geometry
/// with nothing solid in it.
fn build(geometry: &SavedCollision, scale: Vec3) -> Option<SharedShape> {
    profiling::scope!("saved shape");
    let SavedCollision::Hulls { hulls, .. } = geometry else {
        return None;
    };
    let mut pieces: Vec<(Pose, SharedShape)> = hulls
        .iter()
        .filter_map(|h| hull_shape(h, scale))
        .map(|s| (Pose::IDENTITY, s))
        .collect();
    match pieces.len() {
        0 => None,
        1 => pieces.pop().map(|(_, s)| s),
        _ => Some(SharedShape::compound(pieces)),
    }
}
