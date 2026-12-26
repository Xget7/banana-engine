//! Topology edits: vertices and faces, removal, cleanup, triangulation
//! and vertex welding.

use std::collections::BTreeMap;

use rustc_hash::FxHashMap;

use super::*;

impl EditableMesh {
    pub fn from_triangles(positions: &[Vec3], triangles: &[[usize; 3]]) -> Result<Self, MeshError> {
        if triangles.len() > MAX_TRIANGLES as usize {
            return Err(MeshError::Limit {
                limit: MAX_TRIANGLES,
                element: "triangles",
            });
        }
        let mut mesh = Self::new(false);
        let vertices = mesh.batch_add_vertices(positions)?;
        let mut shared = vec![None; vertices.len()];
        for triangle in triangles {
            let mut ids = [0; 3];
            for (id, &index) in ids.iter_mut().zip(triangle) {
                *id = *vertices
                    .get(index)
                    .ok_or_else(|| MeshError::invalid(format!("No vertex {index}")))?;
            }
            mesh.validate_face_vertices(&ids)?;
            let (mut normals, mut uvs, mut colors) = (Vec::new(), Vec::new(), Vec::new());
            for &index in triangle {
                let (normal, uv, color) = match shared[index] {
                    Some(attributes) => attributes,
                    None => mesh.new_corner_attributes()?,
                };
                shared[index] = Some((normal, uv, color));
                normals.push(normal);
                uvs.push(uv);
                colors.push(color);
            }
            mesh.insert_face(&ids, normals, uvs, colors)?;
        }
        Ok(mesh)
    }

    pub fn add_vertex(&mut self, position: Vec3) -> Result<i64, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        if self.vertices.len() >= MAX_VERTICES as usize {
            return Err(MeshError::Limit {
                limit: MAX_VERTICES,
                element: "vertices",
            });
        }
        let id = self.next.alloc(IdKind::Vertex).ok_or(MeshError::Limit {
            limit: MAX_VERTICES,
            element: "vertices",
        })?;
        self.vertices.insert(id, position);
        Ok(id)
    }

    /// Validate a face's vertex IDs: 3 or 4 distinct existing vertices.
    pub(super) fn validate_face_vertices(&self, ids: &[i64]) -> Result<(), MeshError> {
        if !(ids.len() == 3 || ids.len() == 4) {
            return Err(MeshError::invalid(format!(
                "A face needs 3 or 4 vertex IDs, got {}",
                ids.len()
            )));
        }
        for &id in ids {
            self.check_vertex(id)?;
        }
        for i in 0..ids.len() {
            for j in (i + 1)..ids.len() {
                if ids[i] == ids[j] {
                    return Err(MeshError::invalid(format!(
                        "Face lists vertex {} more than once",
                        ids[i]
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn add_face(&mut self, vertex_ids: &[i64]) -> Result<i64, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        self.validate_face_vertices(vertex_ids)?;
        let triangles = if vertex_ids.len() == 4 { 2 } else { 1 };
        if self.triangle_count() + triangles > MAX_TRIANGLES {
            return Err(MeshError::Limit {
                limit: MAX_TRIANGLES,
                element: "triangles",
            });
        }
        let mut normals = Vec::with_capacity(vertex_ids.len());
        let mut uvs = Vec::with_capacity(vertex_ids.len());
        let mut colors = Vec::with_capacity(vertex_ids.len());
        for &v in vertex_ids {
            let (n, u, c) = self.corner_attributes_for(v)?;
            normals.push(n);
            uvs.push(u);
            colors.push(c);
        }
        self.insert_face(vertex_ids, normals, uvs, colors)
    }

    fn insert_face(
        &mut self,
        vertices: &[i64],
        normals: Vec<i64>,
        uvs: Vec<i64>,
        colors: Vec<i64>,
    ) -> Result<i64, MeshError> {
        let id = self.next.alloc(IdKind::Face).ok_or(MeshError::Limit {
            limit: u32::MAX,
            element: "faces",
        })?;
        self.faces.insert(
            id,
            Face {
                vertices: vertices.to_vec(),
                normals,
                uvs,
                colors,
            },
        );
        Ok(id)
    }

    pub fn add_triangle(&mut self, a: i64, b: i64, c: i64) -> Result<i64, MeshError> {
        self.add_face(&[a, b, c])
    }

    /// `SetFaceVertices`: a triangle may become a quad (or back) without
    /// changing its face ID. Existing corners keep their positional
    /// attribute IDs; new corners take the automatic assignment.
    pub fn set_face_vertices(&mut self, face_id: i64, ids: &[i64]) -> Result<(), MeshError> {
        self.check_face(face_id)?;
        let old = self.faces[&face_id].clone();
        if self.fixed_size && ids.len() != old.vertices.len() {
            return Err(MeshError::FixedSize);
        }
        self.validate_face_vertices(ids)?;
        let old_triangles = if old.vertices.len() == 4 { 2 } else { 1 };
        let new_triangles = if ids.len() == 4 { 2 } else { 1 };
        let total = self.triangle_count() - old_triangles + new_triangles;
        if total > MAX_TRIANGLES {
            return Err(MeshError::Limit {
                limit: MAX_TRIANGLES,
                element: "triangles",
            });
        }
        let mut normals = Vec::with_capacity(ids.len());
        let mut uvs = Vec::with_capacity(ids.len());
        let mut colors = Vec::with_capacity(ids.len());
        for (i, &vertex) in ids.iter().enumerate() {
            if i < old.vertices.len() {
                normals.push(old.normals[i]);
                uvs.push(old.uvs[i]);
                colors.push(old.colors[i]);
            } else {
                let (n, u, c) = self.corner_attributes_for(vertex)?;
                normals.push(n);
                uvs.push(u);
                colors.push(c);
            }
        }
        if let Some(face) = self.faces.get_mut(&face_id) {
            face.vertices = ids.to_vec();
            face.normals = normals;
            face.uvs = uvs;
            face.colors = colors;
        }
        Ok(())
    }

    pub fn remove_face(&mut self, face_id: i64) -> Result<(), MeshError> {
        self.check_face(face_id)?;
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        self.faces.remove(&face_id);
        Ok(())
    }

    /// Remove vertices and attributes no remaining face uses. Bones and
    /// FACS poses stay. Returns every removed ID in ascending order.
    pub fn remove_unused(&mut self) -> Result<Vec<i64>, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        let mut used_vertices = rustc_hash::FxHashSet::default();
        let mut used_normals = rustc_hash::FxHashSet::default();
        let mut used_uvs = rustc_hash::FxHashSet::default();
        let mut used_colors = rustc_hash::FxHashSet::default();
        for face in self.faces.values() {
            used_vertices.extend(face.vertices.iter().copied());
            used_normals.extend(face.normals.iter().copied());
            used_uvs.extend(face.uvs.iter().copied());
            used_colors.extend(face.colors.iter().copied());
        }
        let mut removed: Vec<i64> = self
            .vertices
            .keys()
            .copied()
            .filter(|id| !used_vertices.contains(id))
            .collect();
        let removed_normals: Vec<i64> = self
            .normals
            .keys()
            .copied()
            .filter(|id| !used_normals.contains(id))
            .collect();
        let removed_uvs: Vec<i64> = self
            .uvs
            .keys()
            .copied()
            .filter(|id| !used_uvs.contains(id))
            .collect();
        let removed_colors: Vec<i64> = self
            .colors
            .keys()
            .copied()
            .filter(|id| !used_colors.contains(id))
            .collect();
        removed.extend(removed_normals.iter().copied());
        removed.extend(removed_uvs.iter().copied());
        removed.extend(removed_colors);
        removed.sort_unstable();
        for id in &removed {
            self.vertices.remove(id);
            self.normals.remove(id);
            self.uvs.remove(id);
            self.colors.remove(id);
        }
        self.skinning
            .retain(|vertex, _| self.vertices.contains_key(vertex));
        Ok(removed)
    }

    /// Split each quad into two triangles along its better-shaped (and,
    /// for a concave quad, interior) diagonal. Both triangles get new face
    /// IDs and the quad's stops existing (measured). All corner attribute
    /// IDs are kept as they are.
    pub fn triangulate(&mut self) -> Result<(), MeshError> {
        let quads: Vec<i64> = self
            .faces
            .iter()
            .filter(|(_, f)| f.vertices.len() == 4)
            .map(|(&id, _)| id)
            .collect();
        if quads.is_empty() {
            return Ok(());
        }
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        for face_id in quads {
            let Some(old) = self.faces.remove(&face_id) else {
                continue;
            };
            let split = self.choose_quad_split(&old);
            let (first, second) = match split {
                QuadSplit::Diagonal02 => ([0, 1, 2], [0, 2, 3]),
                QuadSplit::Diagonal13 => ([1, 2, 3], [1, 3, 0]),
            };
            let pick = |corners: [usize; 3]| {
                (
                    corners.map(|i| old.vertices[i]).to_vec(),
                    corners.map(|i| old.normals[i]).to_vec(),
                    corners.map(|i| old.uvs[i]).to_vec(),
                    corners.map(|i| old.colors[i]).to_vec(),
                )
            };
            let (fv, fnv, fu, fc) = pick(first);
            let (sv, sn, su, sc) = pick(second);
            self.insert_face(&fv, fnv, fu, fc)?;
            self.insert_face(&sv, sn, su, sc)?;
        }
        Ok(())
    }

    fn choose_quad_split(&self, face: &Face) -> QuadSplit {
        let pos = |i: usize| -> Vec3 {
            self.vertices
                .get(&face.vertices[i])
                .copied()
                .unwrap_or(Vec3::ZERO)
        };
        let [p0, p1, p2, p3] = [pos(0), pos(1), pos(2), pos(3)];
        let normal = self.face_normal(face);
        let quality = |tri: [Vec3; 3]| -> Option<f32> {
            let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]);
            let length = n.length();
            if !length.is_finite() || length <= 1e-12 || n.dot(normal) <= 0.0 {
                return None;
            }
            Some(min_angle(tri))
        };
        let split02 = quality([p0, p1, p2])
            .zip(quality([p0, p2, p3]))
            .map(|(a, b)| (a.min(b), (p2 - p0).length_squared()));
        let split13 = quality([p1, p2, p3])
            .zip(quality([p1, p3, p0]))
            .map(|(a, b)| (a.min(b), (p3 - p1).length_squared()));
        match (split02, split13) {
            (Some(a), Some(b)) => {
                if (b.0 - a.0).abs() <= 1e-6 {
                    if b.1 < a.1 {
                        QuadSplit::Diagonal13
                    } else {
                        QuadSplit::Diagonal02
                    }
                } else if b.0 > a.0 {
                    QuadSplit::Diagonal13
                } else {
                    QuadSplit::Diagonal02
                }
            }
            (Some(_), None) | (None, None) => QuadSplit::Diagonal02,
            (None, Some(_)) => QuadSplit::Diagonal13,
        }
    }

    pub fn merge_vertices(&mut self, tolerance: f32) -> Result<BTreeMap<i64, i64>, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(MeshError::invalid(
                "mergeTolerance must be a finite number of 0 or more",
            ));
        }
        let ids: Vec<i64> = self.vertices.keys().copied().collect();
        let count = ids.len();
        if count < 2 {
            return Ok(BTreeMap::new());
        }
        let mut parent: Vec<usize> = (0..count).collect();
        fn find(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }
        fn union(parent: &mut [usize], a: usize, b: usize) {
            let (a, b) = (find(parent, a), find(parent, b));
            if a != b {
                if a < b {
                    parent[b] = a;
                } else {
                    parent[a] = b;
                }
            }
        }
        let positions: Vec<Vec3> = ids.iter().map(|id| self.vertices[id]).collect();
        if tolerance == 0.0 {
            let mut groups: FxHashMap<(u32, u32, u32), usize> = FxHashMap::default();
            for (i, p) in positions.iter().enumerate() {
                if !p.is_finite() || p.is_nan() {
                    continue;
                }
                let bits = |x: f32| if x == 0.0 { 0 } else { x.to_bits() };
                let key = (bits(p.x), bits(p.y), bits(p.z));
                if let Some(&first) = groups.get(&key) {
                    union(&mut parent, first, i);
                } else {
                    groups.insert(key, i);
                }
            }
        } else {
            let cell = |x: f32| (x / tolerance).floor() as i64;
            let mut grid: FxHashMap<(i64, i64, i64), Vec<usize>> = FxHashMap::default();
            for (i, p) in positions.iter().enumerate() {
                if !p.is_finite() {
                    continue;
                }
                let (cx, cy, cz) = (cell(p.x), cell(p.y), cell(p.z));
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            let Some(bucket) = grid.get(&(
                                cx.saturating_add(dx),
                                cy.saturating_add(dy),
                                cz.saturating_add(dz),
                            )) else {
                                continue;
                            };
                            for &j in bucket {
                                if positions[j].distance(*p) <= tolerance {
                                    union(&mut parent, i, j);
                                }
                            }
                        }
                    }
                }
                grid.entry((cx, cy, cz)).or_default().push(i);
            }
        }
        let mut survivors: FxHashMap<usize, usize> = FxHashMap::default();
        let mut sizes = vec![0_usize; count];
        let mut replace: FxHashMap<i64, i64> = FxHashMap::default();
        let mut merged = Vec::new();
        for i in 0..count {
            let root = find(&mut parent, i);
            sizes[root] += 1;
            let survivor = *survivors.entry(root).or_insert(i);
            if survivor != i {
                replace.insert(ids[i], ids[survivor]);
                merged.push((root, ids[i], ids[survivor]));
            }
        }
        for face in self.faces.values_mut() {
            for vertex in &mut face.vertices {
                if let Some(&new) = replace.get(vertex) {
                    *vertex = new;
                }
            }
        }
        Ok(merged
            .into_iter()
            .filter(|&(root, _, _)| sizes[root] > 2)
            .map(|(_, old, new)| (old, new))
            .collect())
    }
}

enum QuadSplit {
    Diagonal02,
    Diagonal13,
}

/// The smallest angle of a triangle, in radians; used to pick the
/// better-shaped split of a quad.
fn min_angle([a, b, c]: [Vec3; 3]) -> f32 {
    let angle = |vertex: Vec3, p: Vec3, q: Vec3| -> f32 {
        let (u, v) = (p - vertex, q - vertex);
        let denom = u.length() * v.length();
        if denom <= 0.0 {
            return 0.0;
        }
        (u.dot(v) / denom).clamp(-1.0, 1.0).acos()
    };
    angle(a, b, c).min(angle(b, a, c)).min(angle(c, a, b))
}
