use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

use glam::{DVec3, Vec3};
use rapier3d::prelude::Vector;
use rook_types::Hull;
use rustc_hash::FxHashMap;

const WELD: f32 = 1e-5;
const THICKNESS: f64 = 1e-5;
const CANDIDATES: usize = 12;
const VOLUME_ERROR: f64 = 0.01;
pub(super) const EXACT_PIECES: usize = 48;
const EXACT_WORK: usize = 100_000_000;
const CONVEX_ERROR: f64 = 1e-4;

#[derive(Clone, Copy)]
pub(super) struct Plane {
    pub(super) normal: DVec3,
    pub(super) offset: f64,
}

impl Plane {
    pub(super) fn height(self, point: DVec3) -> f64 {
        self.normal.dot(point) - self.offset
    }

    pub(super) fn sides(self, corners: &[DVec3], eps: f64) -> (bool, bool) {
        corners.iter().fold((false, false), |(front, back), &p| {
            let height = self.height(p);
            (front || height > eps, back || height < -eps)
        })
    }
}

#[derive(Clone)]
pub(super) struct Face {
    pub(super) corners: Vec<DVec3>,
    pub(super) plane: Plane,
}

pub(super) type Cell = Vec<Vec<DVec3>>;

pub(super) struct Surface {
    pub(super) faces: Vec<Face>,
    pub(super) low: DVec3,
    pub(super) high: DVec3,
    volume: f64,
}

pub(super) fn thickness(extent: f64) -> f64 {
    THICKNESS * extent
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
        let most = (self.volume + other.volume) * (1.0 + CONVEX_ERROR);
        self.with(other, near).filter(|whole| whole.volume <= most)
    }

    fn with(&self, other: &Self, near: f32) -> Option<Self> {
        let apart =
            self.low.cmpgt(other.high + near).any() || other.low.cmpgt(self.high + near).any();
        if apart {
            return None;
        }
        let points: Vec<Vector> = [&self.hull, &other.hull]
            .iter()
            .flat_map(|hull| hull.positions.iter().map(|&p| Vec3::from_array(p)))
            .collect();
        super::mesh::hull(&points).map(Self::new)
    }
}

pub(super) fn fewer(hulls: Vec<Hull>, most: usize) -> Vec<Hull> {
    let mut pieces: Vec<Option<Piece>> = hulls.into_iter().map(Piece::new).map(Some).collect();
    let mut left = pieces.len();
    let size =
        (pieces.iter().flatten()).fold(0.0_f32, |size, p| size.max((p.high - p.low).max_element()));
    let near = WELD * size;
    let mut pairs = BinaryHeap::new();
    let pair = |pieces: &[Option<Piece>], i: usize, j: usize| {
        let (a, b) = (pieces[i].as_ref()?, pieces[j].as_ref()?);
        let whole = a.with(b, near)?;
        let added = whole.volume - a.volume - b.volume;
        Some((Reverse(added.max(0.0).to_bits()), Reverse((i, j))))
    };
    for i in 0..pieces.len() {
        pairs.extend((i + 1..pieces.len()).filter_map(|j| pair(&pieces, i, j)));
    }
    while left > most {
        let Some((_, Reverse((i, j)))) = pairs.pop() else {
            break;
        };
        let (Some(a), Some(b)) = (&pieces[i], &pieces[j]) else {
            continue;
        };
        let Some(whole) = a.with(b, near) else {
            continue;
        };
        (pieces[i], pieces[j]) = (None, None);
        pieces.push(Some(whole));
        left -= 1;
        let new = pieces.len() - 1;
        pairs.extend((0..new).filter_map(|other| pair(&pieces, other, new)));
    }
    pieces.into_iter().flatten().map(|p| p.hull).collect()
}

pub(super) fn merged(hulls: Vec<Hull>) -> Vec<Hull> {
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
    let eps = thickness((surface.high - surface.low).max_element());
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

pub(super) fn hull_volume(hull: &Hull) -> f64 {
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

pub(super) fn closed_surface(triangles: &[[Vec3; 3]]) -> Option<Surface> {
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

pub(super) fn box_cell(low: DVec3, high: DVec3) -> Cell {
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

pub(super) fn clip(
    corners: &[DVec3],
    plane: Plane,
    side: f64,
    eps: f64,
) -> (Vec<DVec3>, Vec<DVec3>) {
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

pub(super) fn halve(cell: &Cell, plane: Plane, side: f64, eps: f64) -> Cell {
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
}
