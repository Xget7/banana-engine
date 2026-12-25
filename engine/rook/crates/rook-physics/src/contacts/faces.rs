use rapier3d::parry::shape::{
    ConvexPolyhedron, PackedFeatureId, PolygonalFeature, PolygonalFeatureMap, Shape,
};
use rapier3d::prelude::{ContactData, Pose, Real, TrackedContact, Vector};

use super::rolling::Manifold;

const PARRY_CORNERS: u32 = 4;
const KEPT: usize = 4;
const HELD_DEPTH: Real = 1.0e-3;
const HELD_REACH: Real = 1.05;

struct Polygon {
    corners: Vec<Vector>,
    vertices: Vec<PackedFeatureId>,
    edges: Vec<PackedFeatureId>,
    face: PackedFeatureId,
}

#[derive(Clone, Copy)]
struct Point {
    first: Vector,
    second: Vector,
    features: [PackedFeatureId; 2],
    dist: Real,
}

fn wide(hull: &ConvexPolyhedron) -> bool {
    hull.faces()
        .iter()
        .any(|f| f.num_vertices_or_edges > PARRY_CORNERS)
}

fn has_a_wide_face(shape: &dyn Shape) -> bool {
    shape.as_convex_polyhedron().is_some_and(wide)
}

fn flat_sided(shape: &dyn Shape) -> bool {
    shape.as_cuboid().is_some()
        || shape.as_convex_polyhedron().is_some()
        || shape.as_cylinder().is_some()
}

pub(super) fn needs_whole_faces(g1: &dyn Shape, g2: &dyn Shape) -> bool {
    flat_sided(g1) && flat_sided(g2) && (has_a_wide_face(g1) || has_a_wide_face(g2))
}

fn polygon(shape: &dyn Shape, toward: Vector, touch: Vector) -> Option<Polygon> {
    let mut feature = PolygonalFeature::default();
    if let Some(cuboid) = shape.as_cuboid() {
        cuboid.local_support_feature(toward, &mut feature);
    } else if let Some(cylinder) = shape.as_cylinder() {
        cylinder.local_support_feature_toward(toward, touch, &mut feature);
    }
    let count = feature.num_vertices;
    if count > 0 {
        return Some(Polygon {
            corners: feature.vertices[..count].to_vec(),
            vertices: feature.vids[..count].to_vec(),
            edges: feature.eids[..count].to_vec(),
            face: feature.fid,
        });
    }
    let hull = shape.as_convex_polyhedron()?;
    let (id, face) = hull
        .faces()
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.normal.dot(toward).total_cmp(&b.1.normal.dot(toward)))?;
    let first = face.first_vertex_or_edge as usize;
    let range = first..first + face.num_vertices_or_edges as usize;
    let vertices = &hull.vertices_adj_to_face()[range.clone()];
    Some(Polygon {
        corners: vertices
            .iter()
            .map(|&v| hull.points()[v as usize])
            .collect(),
        vertices: vertices
            .iter()
            .map(|&v| PackedFeatureId::vertex(v))
            .collect(),
        edges: hull.edges_adj_to_face()[range]
            .iter()
            .map(|&e| PackedFeatureId::edge(e))
            .collect(),
        face: PackedFeatureId::face(id as u32),
    })
}

type Flat = [Real; 2];

fn cross(a: Flat, b: Flat) -> Real {
    a[0] * b[1] - a[1] * b[0]
}

fn minus(a: Flat, b: Flat) -> Flat {
    [a[0] - b[0], a[1] - b[1]]
}

fn inside(point: Flat, polygon: &[Flat]) -> bool {
    let mut side = 0.0;
    let mut previous = polygon[polygon.len() - 1];
    for &corner in polygon {
        let turn = cross(minus(corner, previous), minus(point, previous));
        previous = corner;
        if side == 0.0 {
            side = turn;
        } else if side * turn < 0.0 {
            return false;
        }
    }
    true
}

fn crossing(a: [Flat; 2], b: [Flat; 2]) -> Option<[Real; 2]> {
    let (along, over) = (minus(a[1], a[0]), minus(b[1], b[0]));
    let denom = cross(along, over);
    if denom.abs() <= Real::EPSILON {
        return None;
    }
    let between = minus(b[0], a[0]);
    let at = [cross(between, over) / denom, cross(between, along) / denom];
    at.iter().all(|&t| t > 0.0 && t < 1.0).then_some(at)
}

fn clip(pos12: &Pose, axis: Vector, one: &Polygon, two: &Polygon) -> Vec<Point> {
    let (right, up) = axis.any_orthonormal_pair();
    let flat = |p: &Vector| [p.dot(right), p.dot(up)];
    let moved: Vec<Vector> = two.corners.iter().map(|&p| pos12 * p).collect();
    let first: Vec<Flat> = one.corners.iter().map(flat).collect();
    let second: Vec<Flat> = moved.iter().map(flat).collect();
    let plane = |c: &[Vector]| (c[2] - c[1]).cross(c[0] - c[1]);
    let mut points = Vec::new();

    let normal = if moved.len() > 2 {
        plane(&moved)
    } else {
        Vector::ZERO
    };
    let denom = normal.dot(axis);
    if denom.abs() > Real::EPSILON {
        for (i, &corner) in one.corners.iter().enumerate() {
            if inside(first[i], &second) {
                let dist = (moved[0] - corner).dot(normal) / denom;
                points.push(Point {
                    first: corner,
                    second: corner + axis * dist,
                    features: [one.vertices[i], two.face],
                    dist,
                });
            }
        }
    }
    let normal = if one.corners.len() > 2 {
        plane(&one.corners)
    } else {
        Vector::ZERO
    };
    let denom = -normal.dot(axis);
    if denom.abs() > Real::EPSILON {
        for (i, &corner) in moved.iter().enumerate() {
            if inside(second[i], &first) {
                let dist = (one.corners[0] - corner).dot(normal) / denom;
                points.push(Point {
                    first: corner - axis * dist,
                    second: corner,
                    features: [one.face, two.vertices[i]],
                    dist,
                });
            }
        }
    }
    let (n, m) = (first.len(), second.len());
    let sides = |corners: usize| if corners == 2 { 1 } else { corners };
    for j in 0..sides(m) {
        for i in 0..sides(n) {
            let edges = [
                [first[i], first[(i + 1) % n]],
                [second[j], second[(j + 1) % m]],
            ];
            if let Some([s, t]) = crossing(edges[0], edges[1]) {
                let a = one.corners[i].lerp(one.corners[(i + 1) % n], s);
                let b = moved[j].lerp(moved[(j + 1) % m], t);
                points.push(Point {
                    first: a,
                    second: b,
                    features: [one.edges[i], two.edges[j]],
                    dist: (b - a).dot(axis),
                });
            }
        }
    }
    points
}

type Old = TrackedContact<ContactData>;

fn cover(points: &[Point], axis: Vector, old: &[Old]) -> Vec<Point> {
    if points.len() <= KEPT {
        return points.to_vec();
    }
    let best = |score: &dyn Fn(&Point) -> Real| {
        (0..points.len())
            .max_by(|&a, &b| score(&points[a]).total_cmp(&score(&points[b])))
            .unwrap_or(0)
    };
    let held = |p: &Point| {
        old.iter()
            .any(|o| o.fid1 == p.features[0] && o.fid2 == p.features[1])
    };
    let reach = |p: &Point| if held(p) { HELD_REACH } else { 1.0 };
    let deepest = best(&|p| {
        if held(p) {
            HELD_DEPTH - p.dist
        } else {
            -p.dist
        }
    });
    let a = points[deepest].first;
    let farthest = best(&|p| (p.first - a).length_squared() * reach(p));
    let ab = points[farthest].first - a;
    let area = |p: &Point| ab.cross(p.first - a).dot(axis);
    let mut kept = vec![deepest, farthest];
    for side in [
        best(&|p| area(p) * reach(p)),
        best(&|p| -area(p) * reach(p)),
    ] {
        if !kept.contains(&side) {
            kept.push(side);
        }
    }
    kept.into_iter().map(|i| points[i]).collect()
}

pub(super) fn whole_faces(
    pos12: &Pose,
    g1: &dyn Shape,
    g2: &dyn Shape,
    prediction: Real,
    old: &[Old],
    manifold: &mut Manifold,
) {
    let Some(deepest) = manifold
        .points
        .iter()
        .min_by(|a, b| a.dist.total_cmp(&b.dist))
    else {
        return;
    };
    let (touch1, touch2) = (deepest.local_p1, deepest.local_p2);
    let (axis, back) = (manifold.local_n1, manifold.local_n2);
    let (Some(one), Some(two)) = (polygon(g1, axis, touch1), polygon(g2, back, touch2)) else {
        return;
    };
    let widest = one.corners.len().max(two.corners.len());
    if widest <= PARRY_CORNERS as usize {
        return;
    }
    let mut points = clip(pos12, axis, &one, &two);
    points.retain(|p| p.dist <= prediction);
    if points.is_empty() {
        return;
    }
    let back = pos12.inverse();
    manifold.clear();
    for p in cover(&points, axis, old) {
        manifold.points.push(TrackedContact::new(
            p.first,
            back * p.second,
            p.features[0],
            p.features[1],
            p.dist,
        ));
    }
    manifold.match_contacts(old);
}
