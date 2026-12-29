use glam::Vec3;
use rook_types::Hull;

use super::mesh::hull;

const DEPTH: u32 = 6;
const KEPT_PERCENT: f32 = 5.0;
const LEAST_GAP: f32 = 0.05;
const FACING: f32 = 0.707;
const SAME_PLANE: f32 = 0.001;
const LEAST_CROSS: f32 = 1e-6;
const SHEET: f32 = 1e-5;
const GRID_STEPS: f32 = 10216.0;

type Triangle = [Vec3; 3];

#[derive(Clone, Copy)]
struct Plane {
    normal: Vec3,
    offset: f32,
}

impl Plane {
    fn new([a, b, c]: Triangle) -> Option<Self> {
        let cross = (b - a).cross(c - a);
        let length = cross.length();
        (length >= LEAST_CROSS).then(|| {
            let normal = cross / length;
            Self {
                normal,
                offset: -normal.dot(a),
            }
        })
    }

    fn matches(self, other: Self, slack: f32) -> bool {
        (self.offset - other.offset).abs() <= slack
            && (self.normal - other.normal).abs().max_element() <= slack
    }
}

struct Grid {
    step: Vec3,
    center: Vec3,
}

impl Grid {
    fn new(piece: &[Triangle]) -> Self {
        let (low, high) = bounds(piece);
        Self {
            step: (high - low) * (1.0 / GRID_STEPS),
            center: (low + high) * 0.5,
        }
    }

    fn cell(&self, point: Vec3) -> Vec3 {
        let per_step = Vec3::select(self.step.cmpgt(Vec3::ZERO), self.step.recip(), Vec3::ZERO);
        ((point - self.center) * per_step).trunc()
    }

    fn corner(&self, cell: Vec3) -> Vec3 {
        cell * self.step + self.center
    }
}

pub(super) fn approximate(triangles: &[Triangle]) -> Vec<Hull> {
    let Some(whole) = snapped_hull(triangles) else {
        return Vec::new();
    };
    let kept = super::split::hull_volume(&whole) as f32 * KEPT_PERCENT / 100.0;
    let mut hulls = Vec::new();
    halve(triangles, whole, kept, DEPTH, &mut hulls);
    super::split::merged(hulls)
}

fn snapped_hull(piece: &[Triangle]) -> Option<Hull> {
    let grid = Grid::new(piece);
    let cells: Vec<Vec3> = piece.iter().flatten().map(|&p| grid.cell(p)).collect();
    let mut snapped = hull(&cells)?;
    for position in &mut snapped.positions {
        *position = grid.corner(Vec3::from_array(*position)).to_array();
    }
    Some(snapped)
}

fn bounds(piece: &[Triangle]) -> (Vec3, Vec3) {
    piece
        .iter()
        .flatten()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), &p| {
            (low.min(p), high.max(p))
        })
}

fn halve(piece: &[Triangle], whole: Hull, kept: f32, depth: u32, hulls: &mut Vec<Hull>) {
    if depth == 0 || !is_hollow(piece, &whole, kept) {
        hulls.push(whole);
        return;
    }
    for half in halves(piece) {
        match snapped_hull(&half) {
            Some(whole) => halve(&half, whole, kept, depth - 1, hulls),
            None => hulls.extend(sheet(&half)),
        }
    }
}

fn is_hollow(piece: &[Triangle], whole: &Hull, kept: f32) -> bool {
    let mut planes: Vec<Plane> = Vec::new();
    for face in whole.indices.as_chunks::<3>().0 {
        let corners = face.map(|i| Vec3::from_array(whole.positions[i as usize]));
        if let Some(plane) = Plane::new(corners)
            && !planes.last().is_some_and(|last| last.matches(plane, 0.0))
        {
            planes.push(plane);
        }
    }
    let mut hollow = 0.0;
    piece.iter().any(|&triangle| {
        hollow += gap_volume(triangle, &planes);
        hollow > kept
    })
}

fn gap_volume(triangle: Triangle, planes: &[Plane]) -> f32 {
    let Some(own) = Plane::new(triangle) else {
        return 0.0;
    };
    let (mut facing, mut gaps) = (FACING, [0.0; 3]);
    for &plane in planes {
        if own.matches(plane, SAME_PLANE) {
            return 0.0;
        }
        let along = own.normal.dot(plane.normal);
        if along > facing {
            let depths = triangle.map(|p| -(plane.normal.dot(p) + plane.offset));
            if depths.iter().any(|&depth| depth > SAME_PLANE) {
                facing = along;
                gaps = depths.map(|depth| depth / along);
            }
        }
    }
    if gaps.iter().all(|gap| gap.abs() <= LEAST_GAP) {
        return 0.0;
    }
    let [a, b, c] = triangle;
    let [d, e, f] = [0, 1, 2].map(|i| triangle[i] + own.normal * gaps[i]);
    let sides = [
        [a, b, c],
        [d, e, f],
        [a, d, e],
        [a, e, b],
        [b, e, f],
        [b, f, c],
        [a, d, f],
        [a, f, c],
    ];
    let volume: f32 = sides.iter().map(|&[a, b, c]| a.dot(b.cross(c))).sum();
    volume.abs() / 6.0
}

fn halves(piece: &[Triangle]) -> [Vec<Triangle>; 2] {
    let (low, high) = bounds(piece);
    let size = high - low;
    let (axis, forward) = if size.z > size.x && size.z > size.y {
        (2, size.x <= size.y)
    } else if size.y > size.x {
        (1, size.x > size.z)
    } else {
        (0, size.z <= size.y)
    };
    let sign = if forward { 1.0 } else { -1.0 };
    let middle = (low[axis] + high[axis]) * 0.5;
    let mut halves = [Vec::new(), Vec::new()];
    for triangle in piece {
        let heights = triangle.map(|p| sign * (p[axis] - middle));
        let mut parts = [Vec::with_capacity(4), Vec::with_capacity(4)];
        for i in 0..3 {
            let j = (i + 1) % 3;
            let (from, to) = (heights[i], heights[j]);
            let side = usize::from(from <= 0.0);
            parts[side].push(triangle[i]);
            if side != usize::from(to <= 0.0) {
                let share = to / (to - from);
                let crossing = triangle[j] * (1.0 - share) + triangle[i] * share;
                parts.iter_mut().for_each(|part| part.push(crossing));
            }
        }
        for (half, part) in halves.iter_mut().zip(parts) {
            half.extend((2..part.len()).map(|k| [part[0], part[k - 1], part[k]]));
        }
    }
    halves
}

fn sheet(piece: &[Triangle]) -> Option<Hull> {
    let grid = Grid::new(piece);
    let corners: Vec<Vec3> = piece
        .iter()
        .flatten()
        .map(|&p| grid.corner(grid.cell(p)))
        .collect();
    let cross = |&[a, b, c]: &Triangle| (b - a).cross(c - a);
    let normal = piece
        .iter()
        .map(cross)
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))?
        .try_normalize()?;
    let origin = corners[0];
    let size = corners
        .iter()
        .fold(0.0_f32, |size, p| size.max(p.distance(origin)));
    let thick: Vec<Vec3> = corners
        .iter()
        .flat_map(|&p| [p + normal * size, p - normal * size])
        .collect();
    let mut sheet = hull(&thick)?;
    for position in &mut sheet.positions {
        let p = Vec3::from_array(*position);
        let height = normal.dot(p - origin);
        *position = (p - normal * height * (1.0 - SHEET)).to_array();
    }
    Some(sheet)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ell(size: Vec3, arm: f32) -> Vec<Triangle> {
        let outline = [
            (0.0, 0.0),
            (size.x, 0.0),
            (size.x, arm),
            (arm, arm),
            (arm, size.y),
            (0.0, size.y),
        ];
        let at = |i: usize, z: f32| Vec3::new(outline[i].0, outline[i].1, z);
        let mut out = Vec::new();
        for i in 1..5 {
            out.push([at(0, size.z), at(i, size.z), at(i + 1, size.z)]);
            out.push([at(0, 0.0), at(i + 1, 0.0), at(i, 0.0)]);
        }
        for i in 0..6 {
            let j = (i + 1) % 6;
            out.push([at(i, 0.0), at(j, 0.0), at(j, size.z)]);
            out.push([at(i, 0.0), at(j, size.z), at(i, size.z)]);
        }
        out
    }

    fn solid(hulls: &[Hull], p: Vec3) -> bool {
        hulls.iter().any(|hull| {
            hull.indices.as_chunks::<3>().0.iter().all(|face| {
                let corners = face.map(|i| Vec3::from_array(hull.positions[i as usize]));
                Plane::new(corners).is_none_or(|plane| plane.normal.dot(p) + plane.offset <= 1e-3)
            })
        })
    }

    #[test]
    fn a_mesh_is_filled_and_left_open_where_studio_does() {
        let sheet = ell(Vec3::new(8.0, 8.0, 12.0), 7.0);
        let slab = ell(Vec3::new(8.0, 8.0, 6.0), 1.5);
        for (name, mesh, x, z, filled, open) in [
            ("a hollow behind a cut", &sheet, 5.0, 4.5, 1.9, 2.1),
            ("a flat piece over it", &sheet, 5.0, 4.5, 8.0, 7.9),
            ("a half that stops early", &slab, 1.625, 4.143, 3.3, 3.45),
            ("a half that is cut on", &slab, 1.625, 1.5, 1.8, 1.95),
        ] {
            let hulls = approximate(mesh);
            assert!(solid(&hulls, Vec3::new(x, filled, z)), "{name}");
            assert!(!solid(&hulls, Vec3::new(x, open, z)), "{name}");
        }
    }
}
