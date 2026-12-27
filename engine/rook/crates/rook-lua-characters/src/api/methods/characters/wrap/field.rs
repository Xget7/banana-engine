use std::collections::BTreeMap;

use glam::{DVec3, Vec2, Vec3};
use rook_dom::EditableMesh;
use rook_types::CFrame;

pub(super) const UV_TOLERANCE: f32 = 1e-4;
const SAME_PLACE: f32 = 1e-4;
const SPREAD: f32 = 0.5;
const REACH_IN_DIAGONALS: f64 = 5.0;
const MOST_SOLVED: usize = 1000;

pub(super) fn barycentric(point: Vec2, a: Vec2, b: Vec2, c: Vec2) -> Option<[f32; 3]> {
    if !point.is_finite() || !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return None;
    }
    let v0 = b - a;
    let v1 = c - a;
    let v2 = point - a;
    let denominator = v0.x * v1.y - v1.x * v0.y;
    if !denominator.is_finite() || denominator.abs() <= 1e-12 {
        return None;
    }
    let v = (v2.x * v1.y - v1.x * v2.y) / denominator;
    let w = (v0.x * v2.y - v2.x * v0.y) / denominator;
    let u = 1.0 - v - w;
    Some([u, v, w])
}

pub(super) fn inside(weights: [f32; 3], epsilon: f32) -> bool {
    weights
        .iter()
        .all(|&weight| (-epsilon..=1.0 + epsilon).contains(&weight))
}

pub(super) fn interpolate_uv(values: [Vec2; 3], weights: [f32; 3]) -> Vec2 {
    values[0] * weights[0] + values[1] * weights[1] + values[2] * weights[2]
}

pub(super) fn placed(origin: CFrame, point: Vec3) -> Vec3 {
    origin.rotation * point + origin.position
}

pub(super) fn uv_area(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs() * 0.5
}

pub(super) fn closest_on_triangle(p: Vec3, [a, b, c]: [Vec3; 3]) -> Option<(Vec3, Vec3)> {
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
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let t = d1 / (d1 - d3);
        return Some((a + ab * t, Vec3::new(1.0 - t, t, 0.0)));
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return Some((c, Vec3::new(0.0, 0.0, 1.0)));
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let t = d2 / (d2 - d6);
        return Some((a + ac * t, Vec3::new(1.0 - t, 0.0, t)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let t = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return Some((b + (c - b) * t, Vec3::new(0.0, 1.0 - t, t)));
    }
    let denominator = 1.0 / (va + vb + vc);
    let v = vb * denominator;
    let w = vc * denominator;
    let u = 1.0 - v - w;
    Some((a * u + b * v + c * w, Vec3::new(u, v, w)))
}

pub(super) struct Field {
    points: Vec<(Vec3, Vec3)>,
}

fn corner_key(position: Vec3, uv: Vec2) -> [u32; 5] {
    let [x, y, z] = (position + Vec3::ZERO).to_array().map(f32::to_bits);
    let [u, v] = (uv + Vec2::ZERO).to_array().map(f32::to_bits);
    [x, y, z, u, v]
}

fn first_vertices(mesh: &EditableMesh) -> BTreeMap<[u32; 5], i64> {
    let mut first = BTreeMap::new();
    for face in mesh.face_ids() {
        let (Ok(vertices), Ok(uvs)) = (mesh.get_face_vertices(face), mesh.get_face_uvs(face))
        else {
            continue;
        };
        for (&vertex, &uv) in vertices.iter().zip(&uvs) {
            let Ok(position) = mesh.get_position(vertex) else {
                continue;
            };
            let key = corner_key(position, mesh.get_uv(uv).unwrap_or(Vec2::ZERO));
            let known = first.entry(key).or_insert(vertex);
            *known = vertex.min(*known);
        }
    }
    first
}

impl Field {
    pub(super) fn new(
        target: &EditableMesh,
        deformer: &EditableMesh,
        target_origin: CFrame,
        deformer_origin: CFrame,
    ) -> Result<Self, String> {
        let order = first_vertices(target);
        let target = target.triangles();
        let deformer = deformer.triangles();
        if deformer.is_empty() {
            return Err("WrapDeformer cage mesh has no faces".into());
        }
        let same_uv = |a: Vec2, b: Vec2| a.distance_squared(b) <= UV_TOLERANCE * UV_TOLERANCE;
        let same_layout = target.len() == deformer.len()
            && target
                .iter()
                .zip(&deformer)
                .all(|(a, b)| (0..3).all(|i| same_uv(a.uvs[i], b.uvs[i])));
        let mut by_uv = BTreeMap::new();
        for (face, triangle) in target.iter().enumerate() {
            for i in 0..3 {
                let pair = if same_layout {
                    Some(deformer[face].positions[i])
                } else {
                    deformer.iter().find_map(|other| {
                        (0..3)
                            .find(|&j| same_uv(other.uvs[j], triangle.uvs[i]))
                            .map(|j| other.positions[j])
                    })
                };
                let position = placed(target_origin, triangle.positions[i]);
                let Some(pair) = pair else { continue };
                let displacement = placed(deformer_origin, pair) - position;
                if position.is_finite() && displacement.is_finite() {
                    let key = corner_key(triangle.positions[i], triangle.uvs[i]);
                    let vertex = order.get(&key).copied().unwrap_or(i64::MAX);
                    let found = (vertex, position, displacement);
                    let first = by_uv.entry([key[3], key[4]]).or_insert(found);
                    if vertex < first.0 {
                        *first = found;
                    }
                }
            }
        }
        let mut by_uv: Vec<_> = by_uv.into_values().collect();
        by_uv.sort_by_key(|&(vertex, _, _)| vertex);
        let mut points = BTreeMap::new();
        for (_, position, displacement) in by_uv {
            points
                .entry((position + Vec3::ZERO).to_array().map(f32::to_bits))
                .or_insert((position, displacement));
        }
        if points.is_empty() {
            return Err(
                "WrapDeformer cage mesh has no UVs matching the WrapTarget cage mesh".into(),
            );
        }
        Ok(Self {
            points: points.into_values().collect(),
        })
    }

    pub(super) fn displacement(&self, point: Vec3) -> Vec3 {
        let Some(&(at, own)) = self.points.iter().min_by(|a, b| {
            a.0.distance_squared(point)
                .total_cmp(&b.0.distance_squared(point))
        }) else {
            return Vec3::ZERO;
        };
        let nearest = at.distance_squared(point);
        if !nearest.is_finite() {
            return Vec3::ZERO;
        }
        if nearest <= SAME_PLACE * SAME_PLACE {
            return own;
        }
        let mut sum = Vec3::ZERO;
        let mut total = 0.0;
        for &(at, displacement) in &self.points {
            let weight = (-(at.distance_squared(point) - nearest) / (SPREAD * SPREAD)).exp();
            sum += displacement * weight;
            total += weight;
        }
        sum / total
    }

    fn solve(&self) -> Option<Vec<DVec3>> {
        let count = self.points.len();
        if count == 0 || count > MOST_SOLVED {
            return None;
        }
        let reach = self.reach();
        let mut rows: Vec<Vec<f64>> = self
            .points
            .iter()
            .map(|&(at, displacement)| {
                self.points
                    .iter()
                    .map(|&(other, _)| kernel(reach, at, other))
                    .chain(displacement.as_dvec3().to_array())
                    .collect()
            })
            .collect();
        for column in 0..count {
            let pivot = (column..count)
                .max_by(|&a, &b| rows[a][column].abs().total_cmp(&rows[b][column].abs()))?;
            rows.swap(column, pivot);
            let (done, below) = rows.split_at_mut(column + 1);
            let lead = &done[column];
            if !lead[column].is_finite() || lead[column].abs() <= 1e-9 {
                return None;
            }
            for row in below {
                let factor = row[column] / lead[column];
                for (value, above) in row[column..].iter_mut().zip(&lead[column..]) {
                    *value -= factor * above;
                }
            }
        }
        let mut weights = vec![DVec3::ZERO; count];
        for column in (0..count).rev() {
            let row = &rows[column];
            let known: DVec3 = (column + 1..count).map(|i| weights[i] * row[i]).sum();
            weights[column] = (DVec3::from_slice(&row[count..]) - known) / row[column];
        }
        Some(weights)
    }

    fn reach(&self) -> f64 {
        let (low, high) = self.points.iter().fold(
            (Vec3::INFINITY, Vec3::NEG_INFINITY),
            |(low, high), &(at, _)| (low.min(at), high.max(at)),
        );
        REACH_IN_DIAGONALS * low.as_dvec3().distance(high.as_dvec3())
    }

    fn spline(&self, weights: &[DVec3], point: Vec3) -> Option<Vec3> {
        let reach = self.reach();
        let sum: DVec3 = self
            .points
            .iter()
            .zip(weights)
            .map(|(&(at, _), &weight)| weight * kernel(reach, point, at))
            .sum();
        sum.is_finite().then(|| sum.as_vec3())
    }
}

fn kernel(reach: f64, a: Vec3, b: Vec3) -> f64 {
    reach - a.as_dvec3().distance(b.as_dvec3())
}

#[derive(Debug, Default)]
pub(crate) struct Solved {
    points: Vec<(Vec3, Vec3)>,
    weights: Option<Vec<DVec3>>,
}

impl Solved {
    fn matches(&self, field: &Field) -> bool {
        self.points.len() == field.points.len()
            && self.points.iter().zip(&field.points).all(|(a, b)| {
                a.0.to_array().map(f32::to_bits) == b.0.to_array().map(f32::to_bits)
                    && a.1.to_array().map(f32::to_bits) == b.1.to_array().map(f32::to_bits)
            })
    }

    pub(super) fn keep(&mut self, field: &Field) {
        if !self.matches(field) {
            self.weights = field.solve();
            self.points.clone_from(&field.points);
        }
    }
}

pub(super) fn deform_mesh(mesh: &EditableMesh, field: &Field, solved: &Solved) -> EditableMesh {
    let spline = solved.weights.as_deref();
    let mut out = mesh.copy_with_fixed_size(true);
    let vertices: Vec<i64> = out.vertex_ids().collect();
    for vertex in vertices {
        if let Ok(position) = out.get_position(vertex) {
            let displacement = spline
                .and_then(|weights| field.spline(weights, position))
                .unwrap_or_else(|| field.displacement(position));
            let _ = out.set_position(vertex, position + displacement);
        }
    }
    let center = out.get_center();
    let vertices: Vec<i64> = out.vertex_ids().collect();
    for vertex in vertices {
        if let Ok(position) = out.get_position(vertex) {
            let _ = out.set_position(vertex, position - center);
        }
    }
    out
}

pub(super) fn deform_cframe(
    mesh: &EditableMesh,
    field: &Field,
    solved: &Solved,
    original: CFrame,
) -> Result<CFrame, String> {
    let spline = solved.weights.as_deref();
    let displacement = match spline.and_then(|weights| field.spline(weights, original.position)) {
        Some(displacement) => displacement,
        None => surface_displacement(mesh, field, original.position)?,
    };
    Ok(CFrame {
        position: original.position + displacement,
        rotation: original.rotation,
    })
}

fn surface_displacement(mesh: &EditableMesh, field: &Field, point: Vec3) -> Result<Vec3, String> {
    let (_, _, weights, vertices) = mesh
        .find_closest_point_on_surface(point)
        .map_err(|e| e.to_string())?;
    let mut displacement = Vec3::ZERO;
    for i in 0..3 {
        let position = mesh.get_position(vertices[i]).map_err(|e| e.to_string())?;
        displacement += field.displacement(position) * weights[i];
    }
    Ok(displacement)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_moves_by_the_spline_over_the_cage_positions() {
        let lift = Vec3::Y;
        let field = Field {
            points: vec![(Vec3::ZERO, lift), (Vec3::new(2.0, 0.0, 0.0), lift)],
        };
        for (point, moved) in [
            (Vec3::ZERO, 1.0),
            (Vec3::new(1.0, 0.0, 0.0), 1.0),
            (Vec3::new(1.0, 10.0, 0.0), -0.005_54),
        ] {
            let got = field.spline(&field.solve().unwrap(), point).unwrap();
            assert!((got.y - moved).abs() < 1e-4, "{point}: {got}");
        }
    }
}
