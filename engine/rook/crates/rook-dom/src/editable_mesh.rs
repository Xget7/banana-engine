//! EditableMesh's offline geometry: vertices and faces with stable IDs,
//! per-corner normal, UV and color attributes, bones with FACS poses, and
//! the local-space geometry queries (`docs/behavior/meshes/editable-mesh.md`).
//!
//! This is data only: nothing draws an EditableMesh yet, and edits do not
//! touch a MeshPart's collision or appearance. Each EditableMesh instance
//! holds one [`EditableMesh`] in the DOM, copied by `Clone` and dropped
//! when the instance is destroyed and collected. IDs are opaque 64-bit
//! values that encode their attribute type above their serial number, so
//! a removed element's ID stays invalid until `Clear` starts the serials
//! over.

use std::collections::BTreeMap;

use glam::{Vec2, Vec3};
use rook_types::{CFrame, Color3};

use crate::{Dom, DomError, InstanceId};

pub use error::MeshError;
use ids::{IdKind, NextIds};

mod attributes;
mod batch;
mod bones;
mod error;
mod ids;
mod queries;
#[cfg(test)]
mod tests;
mod topology;

pub use ids::MeshAttr;

impl Dom {
    pub fn editable_mesh_count(&self) -> usize {
        self.editable_meshes
            .keys()
            .filter(|id| !self.is_destroyed(**id))
            .count()
    }

    /// EditableMesh `id`'s geometry, if it holds one.
    pub fn editable_mesh(&self, id: InstanceId) -> Option<&EditableMesh> {
        self.check_not_freed(id);
        self.editable_meshes.get(&id)
    }

    /// EditableMesh `id`'s geometry for editing, creating an empty one if
    /// the instance has none yet.
    pub fn editable_mesh_mut(&mut self, id: InstanceId) -> Result<&mut EditableMesh, DomError> {
        self.inst(id)?;
        Ok(self
            .editable_meshes
            .entry(id)
            .or_insert_with(|| EditableMesh::new(false)))
    }

    /// Forget EditableMesh `id`'s geometry now (it was destroyed).
    pub fn remove_editable_mesh(&mut self, id: InstanceId) {
        self.editable_meshes.remove(&id);
    }
}

/// The most vertices an EditableMesh may hold (Creator Hub limitation).
pub const MAX_VERTICES: u32 = 60_000;
/// The most triangles an EditableMesh may hold; a quad counts as two.
pub const MAX_TRIANGLES: u32 = 20_000;
/// The most bones an EditableMesh accepts (`AddBone` limits them without
/// naming the number in the Creator Hub; this is Inference).
pub const MAX_BONES: u32 = 256;
/// The longest bone name, in characters (`AddBone`).
pub const MAX_BONE_NAME: usize = 100;

/// A face's triangle with its corner positions and UVs, for offline image
/// projection. Quads contribute their v0-v2 diagonal split.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshTriangle {
    pub positions: [Vec3; 3],
    pub uvs: [Vec2; 3],
    pub normals: [Vec3; 3],
}

/// A vertex's skinning assignment: bone IDs and their matching weights.
#[derive(Debug, Clone, Default)]
struct Skinning {
    bones: Vec<i64>,
    weights: Vec<f32>,
}

/// One face's corners in winding order and each corner's attribute IDs.
#[derive(Debug, Clone)]
struct Face {
    vertices: Vec<i64>,
    normals: Vec<i64>,
    uvs: Vec<i64>,
    colors: Vec<i64>,
}

#[derive(Debug, Clone)]
struct Bone {
    name: String,
    parent: Option<i64>,
    cframe: CFrame,
    is_virtual: bool,
}

/// A mesh's complete editable geometry. See the module docs.
#[derive(Debug, Clone)]
pub struct EditableMesh {
    fixed_size: bool,
    vertices: BTreeMap<i64, Vec3>,
    faces: BTreeMap<i64, Face>,
    /// `None` is an auto-computed normal, `Some(v)` a value set by a script.
    normals: BTreeMap<i64, Option<Vec3>>,
    uvs: BTreeMap<i64, Vec2>,
    colors: BTreeMap<i64, (Color3, f32)>,
    bones: BTreeMap<i64, Bone>,
    bone_order: Vec<i64>,
    skinning: BTreeMap<i64, Skinning>,
    /// FACS base poses by action-unit value: bone ID to its transform.
    facs_poses: BTreeMap<u32, BTreeMap<i64, CFrame>>,
    /// FACS corrective poses by their canonical (sorted) action units.
    facs_correctives: BTreeMap<Vec<u32>, BTreeMap<i64, CFrame>>,
    next: NextIds,
}

fn unit_or_zero(sum: Vec3) -> Vec3 {
    let length = sum.length();
    if length.is_finite() && length > 0.0 {
        sum / length
    } else {
        Vec3::ZERO
    }
}

impl Default for EditableMesh {
    fn default() -> Self {
        Self::new(false)
    }
}

impl EditableMesh {
    pub fn new(fixed_size: bool) -> Self {
        Self {
            fixed_size,
            vertices: BTreeMap::new(),
            faces: BTreeMap::new(),
            normals: BTreeMap::new(),
            uvs: BTreeMap::new(),
            colors: BTreeMap::new(),
            bones: BTreeMap::new(),
            bone_order: Vec::new(),
            skinning: BTreeMap::new(),
            facs_poses: BTreeMap::new(),
            facs_correctives: BTreeMap::new(),
            next: NextIds::default(),
        }
    }

    /// `EditableMesh.FixedSize`: a fixed-size mesh allows changing
    /// positions and attribute values, not adding or removing elements.
    pub fn fixed_size(&self) -> bool {
        self.fixed_size
    }

    /// Freeze this mesh's topology as a fixed-size mesh (used when a mesh
    /// is created from existing geometry with `FixedSize = true`).
    pub fn into_fixed_size(mut self) -> Self {
        self.fixed_size = true;
        self
    }

    /// A copy for a new EditableMesh created from this one, fixed-size or
    /// not according to `fixed_size`.
    pub fn copy_with_fixed_size(&self, fixed_size: bool) -> Self {
        let mut copy = self.clone();
        copy.fixed_size = fixed_size;
        copy
    }

    /// `EditableMesh:Clear()`: remove every vertex, face, attribute, bone
    /// and FACS pose, and start every ID serial over (measured). Refused
    /// on fixed-size meshes.
    pub fn clear(&mut self) -> Result<(), MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        self.vertices.clear();
        self.faces.clear();
        self.normals.clear();
        self.uvs.clear();
        self.colors.clear();
        self.bones.clear();
        self.bone_order.clear();
        self.skinning.clear();
        self.facs_poses.clear();
        self.facs_correctives.clear();
        self.next = NextIds::default();
        Ok(())
    }

    /// `GetCenter()` and `GetSize()` from the vertex bounding box.
    pub fn get_center(&self) -> Vec3 {
        let (min, max) = self.bounds();
        (min + max) * 0.5
    }

    pub fn get_size(&self) -> Vec3 {
        let (min, max) = self.bounds();
        max - min
    }

    /// The axis-aligned bounds over finite vertex positions; zero when
    /// the mesh has no finite vertex. Matches file-mesh bounds' rule of
    /// leaving non-finite positions out.
    fn bounds(&self) -> (Vec3, Vec3) {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        let mut any = false;
        for p in self.vertices.values() {
            if !p.is_finite() {
                continue;
            }
            any = true;
            min = min.min(*p);
            max = max.max(*p);
        }
        if any {
            (min, max)
        } else {
            (Vec3::ZERO, Vec3::ZERO)
        }
    }

    /// The geometric normal of a face in winding order: normalized
    /// cross product for a triangle, normalized area-weighted sum of the
    /// two triangles along the v0-v2 diagonal for a quad. Zero for a
    /// degenerate face.
    fn face_normal(&self, face: &Face) -> Vec3 {
        let pos = |i: usize| -> Vec3 {
            face.vertices
                .get(i)
                .and_then(|id| self.vertices.get(id))
                .copied()
                .unwrap_or(Vec3::ZERO)
        };
        let cross = |a: usize, b: usize, c: usize| -> Vec3 {
            let (p0, p1, p2) = (pos(a), pos(b), pos(c));
            (p1 - p0).cross(p2 - p0)
        };
        let sum = if face.vertices.len() == 4 {
            cross(0, 1, 2) + cross(0, 2, 3)
        } else {
            cross(0, 1, 2)
        };
        let length = sum.length();
        if length.is_finite() && length > 0.0 {
            sum / length
        } else {
            Vec3::ZERO
        }
    }

    /// The value of a normal ID: the script's vector, or the normalized
    /// area-weighted average of the faces using this normal ID. Summing
    /// faces only once each keeps a normal shared by several corners of
    /// one face from being counted more than once.
    fn normal_value(&self, id: i64) -> Vec3 {
        if let Some(Some(v)) = self.normals.get(&id) {
            return *v;
        }
        let mut sum = Vec3::ZERO;
        for face in self.faces.values() {
            if !face.normals.contains(&id) {
                continue;
            }
            sum += self.area_normal(face);
        }
        unit_or_zero(sum)
    }

    fn normal_values(&self) -> BTreeMap<i64, Vec3> {
        let mut sums = BTreeMap::<i64, Vec3>::new();
        for face in self.faces.values() {
            let area = self.area_normal(face);
            for (corner, &id) in face.normals.iter().enumerate() {
                if !face.normals[..corner].contains(&id) {
                    *sums.entry(id).or_default() += area;
                }
            }
        }
        sums.into_iter()
            .map(|(id, sum)| match self.normals.get(&id) {
                Some(Some(set)) => (id, *set),
                _ => (id, unit_or_zero(sum)),
            })
            .collect()
    }

    fn area_normal(&self, face: &Face) -> Vec3 {
        let pos = |i: usize| -> Vec3 {
            face.vertices
                .get(i)
                .and_then(|id| self.vertices.get(id))
                .copied()
                .unwrap_or(Vec3::ZERO)
        };
        let cross = |a: usize, b: usize, c: usize| -> Vec3 {
            let (p0, p1, p2) = (pos(a), pos(b), pos(c));
            (p1 - p0).cross(p2 - p0)
        };
        if face.vertices.len() == 4 {
            cross(0, 1, 2) + cross(0, 2, 3)
        } else {
            cross(0, 1, 2)
        }
    }

    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    pub fn face_ids(&self) -> impl Iterator<Item = i64> + '_ {
        self.faces.keys().copied()
    }

    pub fn face_vertex_ids(&self, id: i64) -> Option<&[i64]> {
        self.faces.get(&id).map(|f| f.vertices.as_slice())
    }

    pub fn vertex_ids(&self) -> impl Iterator<Item = i64> + '_ {
        self.vertices.keys().copied()
    }

    /// `IdDebugString`: `v12`, `f3`, and so on. Type comes from the ID's
    /// tag, which is preserved even after the element is removed.
    pub fn id_debug_string(&self, id: i64) -> Result<String, MeshError> {
        let Some((kind, serial)) = ids::split(id) else {
            return Err(MeshError::invalid(format!("Invalid mesh ID {id}")));
        };
        if serial == 0 {
            return Err(MeshError::invalid(format!("Invalid mesh ID {id}")));
        }
        Ok(format!("{}{serial}", kind.prefix()))
    }

    /// The attribute kind of an existing element ID, for batch methods
    /// that infer their type from IDs. Bones and face IDs report `Face`
    /// for a face and `None` for a bone (and for missing IDs).
    pub fn id_kind(&self, id: i64) -> Option<MeshAttr> {
        Some(match self.existing_kind(id)? {
            IdKind::Vertex => MeshAttr::Vertex,
            IdKind::Face => MeshAttr::Face,
            IdKind::Normal => MeshAttr::Normal,
            IdKind::Uv => MeshAttr::Uv,
            IdKind::Color => MeshAttr::Color,
            IdKind::Bone => return None,
        })
    }

    /// The kind of an ID that names an element that still exists.
    pub(crate) fn existing_kind(&self, id: i64) -> Option<IdKind> {
        let (kind, _) = ids::split(id)?;
        let exists = match kind {
            IdKind::Vertex => self.vertices.contains_key(&id),
            IdKind::Face => self.faces.contains_key(&id),
            IdKind::Normal => self.normals.contains_key(&id),
            IdKind::Uv => self.uvs.contains_key(&id),
            IdKind::Color => self.colors.contains_key(&id),
            IdKind::Bone => self.bones.contains_key(&id),
        };
        exists.then_some(kind)
    }

    pub(crate) fn invalid_id(kind: IdKind, id: i64) -> MeshError {
        MeshError::InvalidId {
            kind: kind.name(),
            id,
        }
    }

    pub(crate) fn check_vertex(&self, id: i64) -> Result<(), MeshError> {
        if self.vertices.contains_key(&id) {
            Ok(())
        } else {
            Err(Self::invalid_id(IdKind::Vertex, id))
        }
    }

    pub(crate) fn check_face(&self, id: i64) -> Result<(), MeshError> {
        if self.faces.contains_key(&id) {
            Ok(())
        } else {
            Err(Self::invalid_id(IdKind::Face, id))
        }
    }

    pub(crate) fn check_normal(&self, id: i64) -> Result<(), MeshError> {
        if self.normals.contains_key(&id) {
            Ok(())
        } else {
            Err(Self::invalid_id(IdKind::Normal, id))
        }
    }

    pub(crate) fn check_uv(&self, id: i64) -> Result<(), MeshError> {
        if self.uvs.contains_key(&id) {
            Ok(())
        } else {
            Err(Self::invalid_id(IdKind::Uv, id))
        }
    }

    pub(crate) fn check_color(&self, id: i64) -> Result<(), MeshError> {
        if self.colors.contains_key(&id) {
            Ok(())
        } else {
            Err(Self::invalid_id(IdKind::Color, id))
        }
    }

    pub(crate) fn check_bone(&self, id: i64) -> Result<(), MeshError> {
        if self.bones.contains_key(&id) {
            Ok(())
        } else {
            Err(Self::invalid_id(IdKind::Bone, id))
        }
    }

    fn quantize(value: f32) -> f32 {
        (value.max(0.0) * 256.0).floor().min(255.0) / 255.0
    }

    pub(crate) fn triangle_count(&self) -> u32 {
        self.faces
            .values()
            .map(|f| if f.vertices.len() == 4 { 2 } else { 1 })
            .sum()
    }

    /// The corner index of `vertex` in `face`.
    fn corner(&self, face: &Face, vertex: i64) -> Option<usize> {
        face.vertices.iter().position(|&v| v == vertex)
    }

    /// The first face (lowest face ID) that uses `vertex`, and the corner
    /// its attributes are reused from by `AddFace`.
    fn first_face_of_vertex(&self, vertex: i64) -> Option<&Face> {
        self.faces.values().find(|f| f.vertices.contains(&vertex))
    }
}
