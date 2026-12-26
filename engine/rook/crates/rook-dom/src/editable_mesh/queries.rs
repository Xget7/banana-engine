//! Topology adjacency and local-space geometry queries: nearest vertex,
//! vertices in a sphere, closest surface point and raycasts.

use super::*;

impl EditableMesh {
    /// Every face's triangles with corner positions and UVs in face order,
    /// splitting quads along their v0-v2 diagonal.
    pub fn triangles(&self) -> Vec<MeshTriangle> {
        let mut out = Vec::new();
        let uv = |id: &i64| self.uvs.get(id).copied().unwrap_or(Vec2::ZERO);
        let normals = self.normal_values();
        for face in self.faces.values() {
            let corner = |i: usize| {
                let position = self
                    .vertices
                    .get(&face.vertices[i])
                    .copied()
                    .unwrap_or(Vec3::ZERO);
                let normal = normals.get(&face.normals[i]).copied().unwrap_or_default();
                (position, uv(&face.uvs[i]), normal)
            };
            let split: &[[usize; 3]] = if face.vertices.len() == 4 {
                &[[0, 1, 2], [0, 2, 3]]
            } else {
                &[[0, 1, 2]]
            };
            for [i0, i1, i2] in split {
                let (p0, uv0, n0) = corner(*i0);
                let (p1, uv1, n1) = corner(*i1);
                let (p2, uv2, n2) = corner(*i2);
                out.push(MeshTriangle {
                    positions: [p0, p1, p2],
                    uvs: [uv0, uv1, uv2],
                    normals: [n0, n1, n2],
                });
            }
        }
        out
    }

    pub fn get_vertex_faces(&self, vertex_id: i64) -> Result<Vec<i64>, MeshError> {
        self.check_vertex(vertex_id)?;
        Ok(self
            .faces
            .iter()
            .filter(|(_, face)| face.vertices.contains(&vertex_id))
            .map(|(&id, _)| id)
            .collect())
    }

    pub fn get_adjacent_vertices(&self, vertex_id: i64) -> Result<Vec<i64>, MeshError> {
        self.check_vertex(vertex_id)?;
        let mut out = Vec::new();
        for face in self.faces.values() {
            let len = face.vertices.len();
            for (i, &v) in face.vertices.iter().enumerate() {
                if v != vertex_id {
                    continue;
                }
                let prev = face.vertices[(i + len - 1) % len];
                let next = face.vertices[(i + 1) % len];
                for neighbor in [prev, next] {
                    if neighbor != vertex_id && !out.contains(&neighbor) {
                        out.push(neighbor);
                    }
                }
            }
        }
        out.sort_unstable();
        Ok(out)
    }

    pub fn get_adjacent_faces(&self, face_id: i64) -> Result<Vec<i64>, MeshError> {
        self.check_face(face_id)?;
        let edges = face_edges(&self.faces[&face_id]);
        let mut out = Vec::new();
        for (&other_id, other) in &self.faces {
            if other_id == face_id {
                continue;
            }
            if face_edges(other).iter().any(|e| edges.contains(e)) {
                out.push(other_id);
            }
        }
        Ok(out)
    }

    pub fn find_closest_vertex(&self, point: Vec3) -> Result<i64, MeshError> {
        let mut best: Option<(i64, f32)> = None;
        for (&id, &p) in &self.vertices {
            let d = p.distance_squared(point);
            if !d.is_finite() {
                continue;
            }
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((id, d));
            }
        }
        best.map(|(id, _)| id).ok_or(MeshError::NoVertices)
    }

    pub fn find_vertices_within_sphere(
        &self,
        center: Vec3,
        radius: f32,
    ) -> Result<Vec<i64>, MeshError> {
        if !radius.is_finite() || radius < 0.0 {
            return Err(MeshError::invalid(
                "radius must be a finite number of 0 or more",
            ));
        }
        let limit = radius * radius;
        Ok(self
            .vertices
            .iter()
            .filter(|&(_, &p)| {
                let d = p.distance_squared(center);
                d.is_finite() && d <= limit
            })
            .map(|(&id, _)| id)
            .collect())
    }

    /// Closest point on any face's triangle (quads split along v0-v2).
    /// Returns (face ID, point, barycentric weights, the 3 vertex IDs the
    /// weights belong to); ties keep the lower face ID and sub-triangle.
    pub fn find_closest_point_on_surface(
        &self,
        point: Vec3,
    ) -> Result<(i64, Vec3, Vec3, [i64; 3]), MeshError> {
        if self.faces.is_empty() {
            return Err(MeshError::NoFaces);
        }
        let mut best: Option<(f32, i64, Vec3, Vec3, [i64; 3])> = None;
        for (&face_id, face) in &self.faces {
            for (tri, vids) in face.triangles_with(&self.vertices) {
                let Some(hit) = closest_on_triangle(point, tri) else {
                    continue;
                };
                let d2 = hit.0.distance_squared(point);
                if !d2.is_finite() {
                    continue;
                }
                if best.is_none_or(|(bd, ..)| d2 < bd) {
                    best = Some((d2, face_id, hit.0, hit.1, vids));
                }
            }
        }
        best.map(|(_, face, point, bary, vids)| (face, point, bary, vids))
            .ok_or(MeshError::NoFaces)
    }

    /// Cast a local-space ray (two-sided) against every face triangle. It
    /// reaches as far as `direction` is long, and a surface exactly at its
    /// end is not hit (measured).
    /// Returns (face ID, hit point, barycentric weights, the 3 vertex IDs);
    /// the nearest non-negative hit wins, ties keep the earlier face.
    pub fn raycast_local(
        &self,
        origin: Vec3,
        direction: Vec3,
    ) -> Option<(i64, Vec3, Vec3, [i64; 3])> {
        if !origin.is_finite() || !direction.is_finite() {
            return None;
        }
        let mut best: Option<(f32, i64, Vec3, Vec3, [i64; 3])> = None;
        for (&face_id, face) in &self.faces {
            for (tri, vids) in face.triangles_with(&self.vertices) {
                let Some((t, bary)) = ray_triangle(origin, direction, tri) else {
                    continue;
                };
                if t >= 1.0 {
                    continue;
                }
                if best.is_none_or(|(bt, ..)| t < bt) {
                    let point = origin + direction * t;
                    best = Some((t, face_id, point, bary, vids));
                }
            }
        }
        best.map(|(_, face, point, bary, vids)| (face, point, bary, vids))
    }
}

fn face_edges(face: &Face) -> std::collections::BTreeSet<(i64, i64)> {
    let mut edges = std::collections::BTreeSet::new();
    let len = face.vertices.len();
    for i in 0..len {
        let a = face.vertices[i];
        let b = face.vertices[(i + 1) % len];
        edges.insert(if a < b { (a, b) } else { (b, a) });
    }
    edges
}

/// Closest point on triangle abc to p, with its barycentric weights for
/// (a, b, c). `None` when the positions aren't finite.
fn closest_on_triangle(p: Vec3, [a, b, c]: [Vec3; 3]) -> Option<(Vec3, Vec3)> {
    if !p.is_finite() || !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return None;
    }
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return Some((a, Vec3::new(1.0, 0.0, 0.0)));
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return Some((b, Vec3::new(0.0, 1.0, 0.0)));
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 && d1 != d3 {
        let v = d1 / (d1 - d3);
        return Some((a + ab * v, Vec3::new(1.0 - v, v, 0.0)));
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return Some((c, Vec3::new(0.0, 0.0, 1.0)));
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 && d2 != d6 {
        let w = d2 / (d2 - d6);
        return Some((a + ac * w, Vec3::new(1.0 - w, 0.0, w)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 && (d4 - d3) + (d5 - d6) != 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return Some((b + (c - b) * w, Vec3::new(0.0, 1.0 - w, w)));
    }
    let sum = va + vb + vc;
    if sum.abs() > 1e-20 && sum.is_finite() {
        let inv = 1.0 / sum;
        let v = vb * inv;
        let w = vc * inv;
        let u = 1.0 - v - w;
        let point = a + ab * v + ac * w;
        if point.is_finite() && [u, v, w].iter().all(|x| x.is_finite()) {
            return Some((point, Vec3::new(u, v, w)));
        }
    }
    // Degenerate (collinear or duplicate-corner) triangle: closest point
    // on one of its edges.
    let edges = [(a, b), (b, c), (c, a)];
    let mut best: Option<(f32, Vec3, Vec3)> = None;
    for (i, (p0, p1)) in edges.iter().enumerate() {
        let (point, t) = closest_on_segment(p, *p0, *p1);
        let d2 = point.distance_squared(p);
        if !d2.is_finite() {
            continue;
        }
        if best.is_none_or(|(bd, ..)| d2 < bd) {
            let bary = match i {
                0 => Vec3::new(1.0 - t, t, 0.0),
                1 => Vec3::new(0.0, 1.0 - t, t),
                _ => Vec3::new(t, 0.0, 1.0 - t),
            };
            best = Some((d2, point, bary));
        }
    }
    best.map(|(_, point, bary)| (point, bary))
}

fn closest_on_segment(p: Vec3, a: Vec3, b: Vec3) -> (Vec3, f32) {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 <= 0.0 || !len2.is_finite() {
        return (a, 0.0);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    (a + ab * t, t)
}

/// Möller-Trumbore ray/triangle intersection, two-sided. Returns the ray
/// parameter and barycentric weights for (a, b, c).
fn ray_triangle(origin: Vec3, direction: Vec3, [a, b, c]: [Vec3; 3]) -> Option<(f32, Vec3)> {
    if !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return None;
    }
    let e1 = b - a;
    let e2 = c - a;
    let pvec = direction.cross(e2);
    let det = e1.dot(pvec);
    if det.abs() < 1e-9 || !det.is_finite() {
        return None;
    }
    let inv = 1.0 / det;
    let tvec = origin - a;
    let u = tvec.dot(pvec) * inv;
    if !(-1e-6..=1.0 + 1e-6).contains(&u) {
        return None;
    }
    let qvec = tvec.cross(e1);
    let v = direction.dot(qvec) * inv;
    if v < -1e-6 || u + v > 1.0 + 1e-6 {
        return None;
    }
    let t = e2.dot(qvec) * inv;
    if t < -1e-6 || !t.is_finite() {
        return None;
    }
    let t = t.max(0.0);
    let w = 1.0 - u - v;
    Some((t, Vec3::new(w, u, v)))
}

impl Face {
    /// The face's triangles with positions, one for a triangle and two
    /// along the v0-v2 diagonal for a quad.
    fn triangles_with(&self, vertices: &BTreeMap<i64, Vec3>) -> Vec<([Vec3; 3], [i64; 3])> {
        let pos = |i: usize| -> Vec3 {
            vertices
                .get(&self.vertices[i])
                .copied()
                .unwrap_or(Vec3::ZERO)
        };
        if self.vertices.len() == 4 {
            vec![
                (
                    [pos(0), pos(1), pos(2)],
                    [self.vertices[0], self.vertices[1], self.vertices[2]],
                ),
                (
                    [pos(0), pos(2), pos(3)],
                    [self.vertices[0], self.vertices[2], self.vertices[3]],
                ),
            ]
        } else {
            vec![(
                [pos(0), pos(1), pos(2)],
                [self.vertices[0], self.vertices[1], self.vertices[2]],
            )]
        }
    }
}
