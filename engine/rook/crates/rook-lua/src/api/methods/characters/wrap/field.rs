use std::collections::BTreeMap;

use glam::{Vec2, Vec3};
use rook_dom::EditableMesh;
use rook_types::CFrame;

pub(super) const UV_TOLERANCE: f32 = 1e-4;
const CONTAINS_EPSILON: f32 = 1e-5;

#[derive(Clone, Copy)]
pub(super) struct Sample {
    pub uv: Vec2,
    pub position: Vec3,
}

pub(super) fn samples(mesh: &EditableMesh) -> Vec<Sample> {
    mesh.triangles()
        .into_iter()
        .flat_map(|t| {
            (0..3).map(move |i| Sample {
                uv: t.uvs[i],
                position: t.positions[i],
            })
        })
        .filter(|s| s.uv.is_finite() && s.position.is_finite())
        .collect()
}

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

pub(super) fn interpolate(values: [Vec3; 3], weights: [f32; 3]) -> Vec3 {
    values[0] * weights[0] + values[1] * weights[1] + values[2] * weights[2]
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

struct FieldTriangle {
    uvs: [Vec2; 3],
    displacement: [Vec3; 3],
}

pub(super) struct Field {
    triangles: Vec<FieldTriangle>,
    samples: Vec<(Vec2, Vec3)>,
}

impl Field {
    pub(super) fn new(
        target: &EditableMesh,
        deformer: &EditableMesh,
        target_origin: CFrame,
        deformer_origin: CFrame,
    ) -> Result<Self, String> {
        let deformer_samples = samples(deformer);
        if deformer_samples.is_empty() {
            return Err("WrapDeformer cage mesh has no faces".into());
        }
        let mut triangles = Vec::new();
        let mut fallback = Vec::new();
        for triangle in target.triangles() {
            let mut displacement = [Vec3::ZERO; 3];
            let mut matched = true;
            for i in 0..3 {
                let position = placed(target_origin, triangle.positions[i]);
                let pair = deformer_samples.iter().find(|sample| {
                    sample.uv.distance_squared(triangle.uvs[i]) <= UV_TOLERANCE * UV_TOLERANCE
                });
                match pair {
                    Some(sample) => {
                        displacement[i] = placed(deformer_origin, sample.position) - position;
                    }
                    None => {
                        matched = false;
                        displacement[i] = Vec3::ZERO;
                    }
                }
                fallback.push((triangle.uvs[i], displacement[i]));
            }
            if !matched
                || uv_area(triangle.uvs[0], triangle.uvs[1], triangle.uvs[2]) <= f32::EPSILON
            {
                continue;
            }
            triangles.push(FieldTriangle {
                uvs: triangle.uvs,
                displacement,
            });
        }
        if triangles.is_empty() {
            return Err(
                "WrapDeformer cage mesh has no UVs matching the WrapTarget cage mesh".into(),
            );
        }
        Ok(Self {
            triangles,
            samples: fallback,
        })
    }

    pub(super) fn displacement(&self, uv: Vec2) -> Vec3 {
        if !uv.is_finite() {
            return Vec3::ZERO;
        }
        for triangle in &self.triangles {
            if let Some(weights) =
                barycentric(uv, triangle.uvs[0], triangle.uvs[1], triangle.uvs[2])
                && inside(weights, CONTAINS_EPSILON)
            {
                return interpolate(triangle.displacement, weights);
            }
        }
        self.samples
            .iter()
            .min_by(|a, b| {
                a.0.distance_squared(uv)
                    .total_cmp(&b.0.distance_squared(uv))
            })
            .map_or(Vec3::ZERO, |&(_, displacement)| displacement)
    }
}

pub(super) fn deform_mesh(mesh: &EditableMesh, field: &Field) -> EditableMesh {
    let mut out = mesh.copy_with_fixed_size(true);
    let mut sums: BTreeMap<i64, (Vec3, f32)> = BTreeMap::new();
    for face in mesh.face_ids() {
        let Some(vertices) = mesh.face_vertex_ids(face) else {
            continue;
        };
        let Ok(uv_ids) = mesh.get_face_uvs(face) else {
            continue;
        };
        for (i, &vertex) in vertices.iter().enumerate() {
            let uv = uv_ids
                .get(i)
                .and_then(|&id| mesh.get_uv(id).ok())
                .unwrap_or(Vec2::ZERO);
            let entry = sums.entry(vertex).or_insert((Vec3::ZERO, 0.0));
            entry.0 += field.displacement(uv);
            entry.1 += 1.0;
        }
    }
    for (vertex, (sum, weight)) in sums {
        if weight <= 0.0 {
            continue;
        }
        if let Ok(position) = out.get_position(vertex) {
            let _ = out.set_position(vertex, position + sum / weight);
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
    original: CFrame,
) -> Result<CFrame, String> {
    let (face, _, weights, vertices) = mesh
        .find_closest_point_on_surface(original.position)
        .map_err(|e| e.to_string())?;
    let mut displacement = Vec3::ZERO;
    for i in 0..3 {
        let uv = mesh
            .get_vertex_face_uv(vertices[i], face)
            .ok()
            .and_then(|id| mesh.get_uv(id).ok())
            .unwrap_or(Vec2::ZERO);
        displacement += field.displacement(uv) * weights[i];
    }
    Ok(CFrame {
        position: original.position + displacement,
        rotation: original.rotation,
    })
}
