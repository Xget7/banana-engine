use glam::{Mat3, Vec3};
use rapier3d::parry::shape::TypedShape;
use rapier3d::prelude::*;

const ROUND_SIDES: u32 = 24;

type Triangles = Vec<[Vec3; 3]>;

pub(super) fn share(shape: &dyn Shape, pose: Pose, levels: &[(f32, f32)]) -> Option<f32> {
    let aabb = shape.compute_aabb(&pose);
    let (low, high) = (aabb.mins.y, aabb.maxs.y);
    if levels.iter().any(|&(a, b)| a <= low && b >= high) {
        return Some(1.0);
    }
    let whole = triangles(shape, pose)?;
    let all = volume(&whole);
    let under: f32 = levels
        .iter()
        .filter(|&&(a, b)| a < high && b > low)
        .map(|&(a, b)| {
            let y = pose.translation.y;
            volume(&cut(&cut(&whole, -1.0, a - y), 1.0, b - y))
        })
        .sum();
    (under > 0.0 && all > 0.0).then(|| (under / all).min(1.0))
}

pub(super) fn lean(middle: Vec3, turn: Mat3, half: Vec3, levels: &[(f32, f32)]) -> Vec3 {
    let tall =
        turn.x_axis.y.abs() * half.x + turn.y_axis.y.abs() * half.y + turn.z_axis.y.abs() * half.z;
    let (mut weight, mut moment) = (0.0, Vec3::ZERO);
    for corner in 0..8 {
        let side = |bit: i32| if corner & bit == 0 { -0.5 } else { 0.5 };
        let at = turn * (half * Vec3::new(side(1), side(2), side(4)));
        let (low, high) = (middle.y + at.y - tall * 0.5, middle.y + at.y + tall * 0.5);
        let under: f32 = levels
            .iter()
            .map(|&(a, b)| (b.min(high) - a.max(low)).max(0.0))
            .sum();
        weight += under;
        moment += at * under;
    }
    if weight > 0.0 {
        moment / weight
    } else {
        Vec3::ZERO
    }
}

fn triangles(shape: &dyn Shape, pose: Pose) -> Option<Triangles> {
    let (vertices, indices) = match shape.as_typed_shape() {
        TypedShape::Cuboid(s) => s.to_trimesh(),
        TypedShape::Ball(s) => s.to_trimesh(ROUND_SIDES, ROUND_SIDES),
        TypedShape::Cylinder(s) => s.to_trimesh(ROUND_SIDES),
        TypedShape::ConvexPolyhedron(s) => s.to_trimesh(),
        TypedShape::RoundConvexPolyhedron(s) => s.inner_shape.to_trimesh(),
        _ => return None,
    };
    let at: Vec<Vec3> = vertices
        .into_iter()
        .map(|p| pose * p - pose.translation)
        .collect();
    Some(
        indices
            .into_iter()
            .map(|t| t.map(|i| at[i as usize]))
            .collect(),
    )
}

fn volume(triangles: &[[Vec3; 3]]) -> f32 {
    triangles
        .iter()
        .map(|[a, b, c]| a.dot(b.cross(*c)))
        .sum::<f32>()
        / 6.0
}

fn cut(triangles: &[[Vec3; 3]], side: f32, bound: f32) -> Triangles {
    let beyond = |p: Vec3| side * (p.y - bound);
    let mut kept = Vec::with_capacity(triangles.len() * 2);
    let mut hub = None;
    for t in triangles {
        let mut polygon = [Vec3::ZERO; 4];
        let mut n = 0;
        let (mut left, mut back) = (None, None);
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let (da, db) = (beyond(a), beyond(b));
            if da <= 0.0 {
                polygon[n] = a;
                n += 1;
            }
            if (da <= 0.0) != (db <= 0.0) {
                let p = a + (b - a) * (da / (da - db));
                polygon[n] = p;
                n += 1;
                if da <= 0.0 {
                    left = Some(p);
                } else {
                    back = Some(p);
                }
            }
        }
        for i in 2..n {
            kept.push([polygon[0], polygon[i - 1], polygon[i]]);
        }
        if let (Some(left), Some(back)) = (left, back) {
            let hub = *hub.get_or_insert(left);
            kept.push([hub, back, left]);
        }
    }
    kept
}
