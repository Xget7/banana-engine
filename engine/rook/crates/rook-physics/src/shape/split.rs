use std::collections::VecDeque;

use glam::{DVec3, Vec3};
use rapier3d::prelude::Vector;
use rook_types::Hull;
use rustc_hash::FxHashMap;

const WELD: f32 = 1e-5;
const THICKNESS: f64 = 1e-5;
const CANDIDATES: usize = 12;
const VOLUME_ERROR: f64 = 0.01;
const EXACT_PIECES: usize = 48;
const EXACT_WORK: usize = 100_000_000;
const CONVEX_ERROR: f64 = 1e-4;
const HALVINGS: u32 = 6;

#[derive(Clone, Copy)]
struct Plane {
    normal: DVec3,
    offset: f64,
}

impl Plane {
    fn height(self, point: DVec3) -> f64 {
        self.normal.dot(point) - self.offset
    }

    fn sides(self, corners: &[DVec3], eps: f64) -> (bool, bool) {
        corners.iter().fold((false, false), |(front, back), &p| {
            let height = self.height(p);
            (front || height > eps, back || height < -eps)
        })
    }
}

#[derive(Clone)]
struct Face {
    corners: Vec<DVec3>,
    plane: Plane,
}

type Cell = Vec<Vec<DVec3>>;

struct Surface {
    faces: Vec<Face>,
    low: DVec3,
    high: DVec3,
    volume: f64,
}

pub(super) fn split_exact(triangles: &[[Vec3; 3]]) -> Option<Vec<Hull>> {
    cut(triangles, EXACT_PIECES, EXACT_WORK).map(merged)
}

struct Piece {
    hull: Hull,
    volume: f64,
    low: Vec3,
    high: Vec3,
}

impl Piece {
    fn new(hull: Hull) -> Self {
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for &p in &hull.positions {
            low = low.min(Vec3::from_array(p));
            high = high.max(Vec3::from_array(p));
        }
        Self {
            volume: hull_volume(&hull),
            hull,
            low,
            high,
        }
    }

    fn joined(&self, other: &Self, near: f32) -> Option<Self> {
        let apart =
            self.low.cmpgt(other.high + near).any() || other.low.cmpgt(self.high + near).any();
        if apart {
            return None;
        }
        let points: Vec<Vector> = [&self.hull, &other.hull]
            .iter()
            .flat_map(|hull| hull.positions.iter().map(|&p| Vec3::from_array(p)))
            .collect();
        let whole = Self::new(super::mesh::hull(&points)?);
        (whole.volume <= (self.volume + other.volume) * (1.0 + CONVEX_ERROR)).then_some(whole)
    }
}

fn merged(hulls: Vec<Hull>) -> Vec<Hull> {
    let mut pieces: Vec<Piece> = hulls.into_iter().map(Piece::new).collect();
    let size = pieces
        .iter()
        .fold(0.0_f32, |size, p| size.max((p.high - p.low).max_element()));
    let near = WELD * size;
    let mut changed = true;
    while changed {
        changed = false;
        let mut i = 0;
        while i < pieces.len() {
            let mut j = i + 1;
            while j < pieces.len() {
                if let Some(whole) = pieces[i].joined(&pieces[j], near) {
                    pieces[i] = whole;
                    pieces.swap_remove(j);
                    changed = true;
                } else {
                    j += 1;
                }
            }
            i += 1;
        }
    }
    pieces.into_iter().map(|p| p.hull).collect()
}

fn cut(triangles: &[[Vec3; 3]], limit: usize, budget: usize) -> Option<Vec<Hull>> {
    let surface = closed_surface(triangles)?;
    let eps = THICKNESS * (surface.high - surface.low).max_element();
    let bounds = box_cell(surface.low, surface.high);
    let pieces: Vec<Hull> = solid_cells(surface.faces, bounds, eps, limit, budget)?
        .into_iter()
        .filter_map(|cell| {
            let points: Vec<Vector> = cell.iter().flatten().map(|p| p.as_vec3()).collect();
            super::mesh::hull(&points)
        })
        .collect();
    let covered: f64 = pieces.iter().map(hull_volume).sum();
    let matches = (covered - surface.volume).abs() <= VOLUME_ERROR * surface.volume;
    (matches && !pieces.is_empty()).then_some(pieces)
}

pub(super) fn halved(triangles: &[[Vec3; 3]]) -> Option<Vec<Hull>> {
    let surface = closed_surface(triangles)?;
    let eps = THICKNESS * (surface.high - surface.low).max_element();
    let mut hulls = Vec::new();
    let bounds = (surface.low, surface.high);
    halve_piece(&surface.faces, &surface.faces, bounds, 0, eps, &mut hulls);
    (!hulls.is_empty()).then(|| merged(hulls))
}

fn halve_piece(
    surface: &[Face],
    faces: &[Face],
    cell: (DVec3, DVec3),
    depth: u32,
    eps: f64,
    hulls: &mut Vec<Hull>,
) {
    let mut points: Vec<DVec3> = faces.iter().flat_map(|f| f.corners.clone()).collect();
    let center = (cell.0 + cell.1) * 0.5;
    for i in 0..8 {
        let bits = glam::BVec3::new(i & 1 != 0, i & 2 != 0, i & 4 != 0);
        let corner = DVec3::select(bits, cell.1, cell.0);
        if encloses(surface, corner.lerp(center, 1e-4)) {
            points.push(corner);
        }
    }
    let corners: Vec<Vector> = points.iter().map(|p| p.as_vec3()).collect();
    let Some(hull) = super::mesh::hull(&corners) else {
        return;
    };
    let convex = faces.iter().all(|face| {
        hull.positions
            .iter()
            .all(|&p| face.plane.height(Vec3::from_array(p).as_dvec3()) <= eps)
    });
    if depth == HALVINGS || convex {
        hulls.push(hull);
        return;
    }
    let (low, high) = points
        .iter()
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(low, high), &p| {
            (low.min(p), high.max(p))
        });
    let size = high - low;
    let longest = size.max_element() * (1.0 - 1e-6);
    let axis = (0..3).find(|&i| size[i] >= longest).unwrap_or(0);
    let mut normal = DVec3::ZERO;
    normal[axis] = 1.0;
    let plane = Plane {
        normal,
        offset: (low[axis] + high[axis]) * 0.5,
    };
    for side in [-1.0, 1.0] {
        let kept: Vec<Face> = faces
            .iter()
            .filter(|face| {
                let on = face.corners.iter().all(|&p| plane.height(p).abs() <= eps);
                !(on && side > 0.0 && face.plane.normal[axis] > 0.0)
            })
            .filter_map(|face| {
                let corners = clip(&face.corners, plane, side, eps).0;
                has_area(&corners, eps).then_some(Face {
                    corners,
                    plane: face.plane,
                })
            })
            .collect();
        let mut child = cell;
        if side < 0.0 {
            child.1[axis] = child.1[axis].min(plane.offset);
        } else {
            child.0[axis] = child.0[axis].max(plane.offset);
        }
        halve_piece(surface, &kept, child, depth + 1, eps, hulls);
    }
}

fn has_area(corners: &[DVec3], eps: f64) -> bool {
    corners.len() >= 3
        && corners[1..].windows(2).any(|pair| {
            let (a, b) = (pair[0] - corners[0], pair[1] - corners[0]);
            a.cross(b).length() > eps * a.length().max(b.length())
        })
}

fn encloses(surface: &[Face], point: DVec3) -> bool {
    let turns: f64 = surface
        .iter()
        .map(|face| {
            let [a, b, c] = [0, 1, 2].map(|i| face.corners[i] - point);
            let (x, y, z) = (a.length(), b.length(), c.length());
            let below = x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y;
            a.dot(b.cross(c)).atan2(below)
        })
        .sum();
    turns > std::f64::consts::PI
}

pub(super) fn is_solid(triangles: &[[Vec3; 3]]) -> bool {
    closed_surface(triangles).is_some()
}

fn hull_volume(hull: &Hull) -> f64 {
    let at = |i: u32| Vec3::from_array(hull.positions[i as usize]).as_dvec3();
    let origin = at(0);
    hull.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|f| {
            let [a, b, c] = f.map(|i| at(i) - origin);
            a.dot(b.cross(c)) / 6.0
        })
        .sum::<f64>()
        .abs()
}

fn closed_surface(triangles: &[[Vec3; 3]]) -> Option<Surface> {
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for &p in triangles.iter().flatten() {
        if !p.is_finite() {
            return None;
        }
        low = low.min(p);
        high = high.max(p);
    }
    let extent = (high - low).max_element();
    if !extent.is_finite() || extent <= 0.0 {
        return None;
    }
    let mut welded: FxHashMap<[i64; 3], u32> = FxHashMap::default();
    let mut points: Vec<DVec3> = Vec::new();
    let mut edges: FxHashMap<(u32, u32), i32> = FxHashMap::default();
    let mut kept: Vec<[u32; 3]> = Vec::new();
    for triangle in triangles {
        let ids = triangle.map(|p| {
            let key = ((p - low) / (extent * WELD))
                .to_array()
                .map(|x| x.round() as i64);
            *welded.entry(key).or_insert_with(|| {
                points.push(p.as_dvec3());
                points.len() as u32 - 1
            })
        });
        if ids[0] == ids[1] || ids[1] == ids[2] || ids[2] == ids[0] {
            continue;
        }
        for i in 0..3 {
            let (a, b) = (ids[i], ids[(i + 1) % 3]);
            *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
        }
        kept.push(ids);
    }
    if edges.values().any(|&balance| balance != 0) {
        return None;
    }
    let (low, high) = (low.as_dvec3(), high.as_dvec3());
    let signed: f64 = kept
        .iter()
        .map(|ids| {
            let [a, b, c] = ids.map(|i| points[i as usize] - low);
            a.dot(b.cross(c)) / 6.0
        })
        .sum();
    let size = high - low;
    if signed.abs() <= THICKNESS * size.x * size.y * size.z {
        return None;
    }
    let faces = kept
        .iter()
        .filter_map(|ids| {
            let [a, mut b, mut c] = ids.map(|i| points[i as usize]);
            if signed < 0.0 {
                std::mem::swap(&mut b, &mut c);
            }
            let cross = (b - a).cross(c - a);
            let longest = (b - a).length().max((c - a).length()).max((c - b).length());
            (cross.length() > THICKNESS * f64::from(extent) * longest).then(|| {
                let normal = cross.normalize();
                Face {
                    corners: vec![a, b, c],
                    plane: Plane {
                        normal,
                        offset: normal.dot(a),
                    },
                }
            })
        })
        .collect();
    Some(Surface {
        faces,
        low,
        high,
        volume: signed.abs(),
    })
}

fn box_cell(low: DVec3, high: DVec3) -> Cell {
    let corner = |i: usize| {
        DVec3::select(
            glam::BVec3::new(i & 1 != 0, i & 2 != 0, i & 4 != 0),
            high,
            low,
        )
    };
    [
        [0, 2, 6, 4],
        [1, 5, 7, 3],
        [0, 4, 5, 1],
        [2, 3, 7, 6],
        [0, 1, 3, 2],
        [4, 6, 7, 5],
    ]
    .iter()
    .map(|face| face.iter().map(|&i| corner(i)).collect())
    .collect()
}

fn solid_cells(
    faces: Vec<Face>,
    bounds: Cell,
    eps: f64,
    limit: usize,
    budget: usize,
) -> Option<Vec<Cell>> {
    let mut solid = Vec::new();
    let mut open = VecDeque::from([(faces, bounds)]);
    let mut work = 0;
    while let Some((faces, cell)) = open.pop_front() {
        if faces.is_empty() {
            return None;
        }
        let chosen = splitter(&faces, eps, &mut work);
        if work > budget {
            return None;
        }
        let plane = faces[chosen].plane;
        let (mut front, mut back) = (Vec::new(), Vec::new());
        for (i, face) in faces.into_iter().enumerate() {
            if i == chosen {
                continue;
            }
            match plane.sides(&face.corners, eps) {
                (true, false) => front.push(face),
                (false, true) => back.push(face),
                (true, true) => {
                    for (side, list) in [(1.0, &mut front), (-1.0, &mut back)] {
                        let corners = clip(&face.corners, plane, side, eps).0;
                        if corners.len() >= 3 {
                            list.push(Face {
                                corners,
                                plane: face.plane,
                            });
                        }
                    }
                }
                (false, false) => {}
            }
        }
        if !front.is_empty() {
            open.push_back((front, halve(&cell, plane, 1.0, eps)));
        }
        let behind = halve(&cell, plane, -1.0, eps);
        if back.is_empty() {
            solid.push(behind);
        } else {
            open.push_back((back, behind));
        }
        if solid.len() + open.len() > limit {
            return None;
        }
    }
    Some(solid)
}

fn splitter(faces: &[Face], eps: f64, work: &mut usize) -> usize {
    let step = faces.len().div_ceil(CANDIDATES);
    let mut best = (usize::MAX, 0);
    for i in (0..faces.len()).step_by(step) {
        let (mut front, mut back, mut cut) = (0_usize, 0_usize, 0_usize);
        for face in faces {
            match faces[i].plane.sides(&face.corners, eps) {
                (true, true) => cut += 1,
                (true, false) => front += 1,
                (false, true) => back += 1,
                (false, false) => {}
            }
        }
        *work += faces.len();
        let score = 8 * cut + front.abs_diff(back);
        if score < best.0 {
            best = (score, i);
        }
    }
    best.1
}

fn clip(corners: &[DVec3], plane: Plane, side: f64, eps: f64) -> (Vec<DVec3>, Vec<DVec3>) {
    let (mut kept, mut on) = (Vec::new(), Vec::new());
    for (i, &a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        let (from, to) = (side * plane.height(a), side * plane.height(b));
        if from >= -eps {
            kept.push(a);
            if from <= eps {
                on.push(a);
            }
        }
        if (from > eps && to < -eps) || (from < -eps && to > eps) {
            let crossing = a + (b - a) * (from / (from - to));
            kept.push(crossing);
            on.push(crossing);
        }
    }
    (kept, on)
}

fn halve(cell: &Cell, plane: Plane, side: f64, eps: f64) -> Cell {
    let mut faces = Vec::new();
    let mut ring: Vec<DVec3> = Vec::new();
    for face in cell {
        let (kept, on) = clip(face, plane, side, eps);
        if kept.len() >= 3 && kept.iter().any(|&p| plane.height(p).abs() > eps) {
            faces.push(kept);
        }
        for point in on {
            if !ring.iter().any(|&p| p.distance_squared(point) <= eps * eps) {
                ring.push(point);
            }
        }
    }
    if ring.len() >= 3 {
        let center = ring.iter().sum::<DVec3>() / ring.len() as f64;
        let across = (ring[0] - center).normalize_or_zero();
        let up = plane.normal.cross(across);
        let turn = |point: DVec3| {
            let (x, y) = ((point - center).dot(across), (point - center).dot(up));
            let sum = x.abs() + y.abs();
            let along = if sum > 0.0 { x / sum } else { 1.0 };
            if y < 0.0 { along - 1.0 } else { 1.0 - along }
        };
        ring.sort_by(|&a, &b| turn(a).total_cmp(&turn(b)));
        faces.push(ring);
    }
    faces
}

#[cfg(test)]
mod tests {
    use super::*;

    type Soup = Vec<[Vec3; 3]>;

    fn prism(outline: &[(f32, f32)], fan: &[[usize; 3]]) -> Soup {
        let at = |i: usize, z: f32| Vec3::new(outline[i].0, outline[i].1, z);
        let mut out = Vec::new();
        for &[a, b, c] in fan {
            out.push([at(a, 2.0), at(b, 2.0), at(c, 2.0)]);
            out.push([at(a, 0.0), at(c, 0.0), at(b, 0.0)]);
        }
        for i in 0..outline.len() {
            let j = (i + 1) % outline.len();
            out.push([at(i, 0.0), at(j, 0.0), at(j, 2.0)]);
            out.push([at(i, 0.0), at(j, 2.0), at(i, 2.0)]);
        }
        out
    }

    fn corner() -> Soup {
        prism(
            &[
                (0.0, 0.0),
                (6.0, 0.0),
                (6.0, 1.0),
                (1.0, 1.0),
                (1.0, 6.0),
                (0.0, 6.0),
            ],
            &[[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]],
        )
    }

    fn comb(teeth: usize) -> Soup {
        (0..teeth)
            .flat_map(|i| {
                let by = Vec3::new(i as f32 * 8.0, 0.0, 0.0);
                corner().into_iter().map(move |t| t.map(|p| p + by))
            })
            .collect()
    }

    fn with(mut soup: Soup, extra: [Vec3; 3]) -> Soup {
        soup.push(extra);
        soup
    }

    #[test]
    fn a_broken_or_large_mesh_is_split_cleanly_or_not_at_all() {
        let l = corner();
        let at = l[0][0];
        let jittered: Soup = l
            .iter()
            .enumerate()
            .map(|(i, t)| t.map(|p| p + Vec3::splat(i as f32 * 1e-7)))
            .collect();
        let inside_out: Soup = l.iter().map(|&[a, b, c]| [a, c, b]).collect();
        for (name, soup, pieces) in [
            ("nothing", Vec::new(), None),
            (
                "a face without area",
                with(l.clone(), [at, at, l[0][1]]),
                Some(2),
            ),
            ("vertices that almost meet", jittered, Some(2)),
            ("inside out", inside_out, Some(2)),
            ("a missing face", l[1..].to_vec(), None),
            (
                "a loose face",
                with(l.clone(), [Vec3::ZERO, Vec3::X * 9.0, Vec3::Z * 9.0]),
                None,
            ),
            (
                "a flat sheet seen from both sides",
                vec![l[0], [l[0][0], l[0][2], l[0][1]]],
                None,
            ),
            (
                "a vertex that is no number",
                with(l.clone(), [Vec3::NAN, at, at]),
                None,
            ),
            (
                "two shells in one place",
                [l.clone(), l.clone()].concat(),
                None,
            ),
            ("eight separate corners", comb(8), Some(16)),
            ("nine separate corners", comb(9), None),
        ] {
            let cut = cut(&soup, 16, EXACT_WORK);
            assert_eq!(cut.map(|p| p.len()), pieces, "{name}");
        }
    }

    #[test]
    fn a_decomposed_mesh_is_cut_exactly_only_up_to_the_piece_limit() {
        use super::super::mesh::{MeshHulls, mesh_hulls};
        for (teeth, exact) in [(24, true), (25, false)] {
            let pieces = mesh_hulls(&comb(teeth), MeshHulls::Decomposed).len();
            assert_eq!(pieces == 2 * teeth, exact, "{teeth} corners: {pieces}");
        }
    }

    #[test]
    fn default_fidelity_fills_a_notch_as_studio_does() {
        use super::super::mesh::{MeshHulls, mesh_hulls};
        let u = prism(
            &[
                (0.0, 0.0),
                (8.0, 0.0),
                (8.0, 6.0),
                (6.0, 6.0),
                (6.0, 2.0),
                (2.0, 2.0),
                (2.0, 6.0),
                (0.0, 6.0),
            ],
            &[
                [0, 1, 4],
                [1, 2, 3],
                [1, 3, 4],
                [0, 4, 5],
                [0, 5, 7],
                [5, 6, 7],
            ],
        );
        for (name, mesh, filled, open) in [
            ("an L", corner(), [1.2, 1.2], [1.3, 1.3]),
            ("the right of a U", u.clone(), [5.5, 2.4], [5.5, 2.6]),
            ("the left of a U", u, [2.5, 1.9], [2.5, 2.1]),
        ] {
            let hulls = mesh_hulls(&mesh, MeshHulls::Approximate);
            let inside = |[x, y]: [f32; 2]| {
                hulls.iter().any(|hull| {
                    let at = |i: u32| Vec3::from_array(hull.positions[i as usize]);
                    hull.indices.as_chunks::<3>().0.iter().all(|f| {
                        let [a, b, c] = f.map(at);
                        (b - a).cross(c - a).dot(Vec3::new(x, y, 1.0) - a) <= 0.0
                    })
                })
            };
            assert!(inside(filled), "{name} is not filled at {filled:?}");
            assert!(!inside(open), "{name} is filled at {open:?}");
        }
    }

    #[test]
    fn a_split_is_the_same_every_time() {
        let mesh = comb(5);
        assert_eq!(halved(&mesh), halved(&mesh));
    }
}
