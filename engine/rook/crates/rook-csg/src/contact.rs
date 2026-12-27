use std::collections::BTreeMap;
use std::f64::consts::TAU;

use glam::DVec3;
use rook_types::disjoint::root;

use super::Polygon;
use super::cut::Points;

const TOUCH: f64 = 1e-4;
const FEWEST_FACES: usize = 4;

struct Side {
    polygon: usize,
    forward: bool,
    toward: DVec3,
}

fn inner(points: &[DVec3], sorted: &[Vec<(f64, usize)>; 3], a: usize, b: usize) -> Vec<usize> {
    let (from, to) = (points[a], points[b]);
    let along = to - from;
    let (low, high) = (from.min(to), from.max(to));
    let reach = [0, 1, 2].map(|axis| {
        let first = sorted[axis].partition_point(|x| x.0 < low[axis] - TOUCH);
        let last = sorted[axis].partition_point(|x| x.0 <= high[axis] + TOUCH);
        &sorted[axis][first..last]
    });
    let narrowest = reach.into_iter().min_by_key(|x| x.len()).unwrap_or(&[]);
    let mut found: Vec<(f64, usize)> = (narrowest.iter())
        .filter_map(|&(_, i)| {
            let t = (points[i] - from).dot(along) / along.length_squared();
            (i != a
                && i != b
                && t > 0.0
                && t < 1.0
                && (from + along * t).distance(points[i]) <= TOUCH)
                .then_some((t, i))
        })
        .collect();
    found.sort_by(|x, y| x.0.total_cmp(&y.0));
    found.into_iter().map(|x| x.1).collect()
}

struct Line {
    along: DVec3,
    sides: Vec<Side>,
}

fn lines(
    polygons: &[Polygon],
    rings: &[Vec<usize>],
    points: &[DVec3],
) -> BTreeMap<(usize, usize), Line> {
    let sorted = [0, 1, 2].map(|axis| {
        let mut along: Vec<(f64, usize)> = (points.iter().enumerate())
            .map(|(i, p)| (p[axis], i))
            .collect();
        along.sort_by(|a, b| a.0.total_cmp(&b.0));
        along
    });
    let mut lines: BTreeMap<(usize, usize), Line> = BTreeMap::new();
    for (polygon, ring) in rings.iter().enumerate() {
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            if a == b {
                continue;
            }
            let toward = polygons[polygon].normal.cross(points[b] - points[a]);
            let mut previous = a;
            for next in inner(points, &sorted, a, b).into_iter().chain([b]) {
                if previous != next {
                    let key = (previous.min(next), previous.max(next));
                    let line = lines.entry(key).or_insert_with(|| Line {
                        along: (points[key.1] - points[key.0]).normalize_or_zero(),
                        sides: Vec::new(),
                    });
                    line.sides.push(Side {
                        polygon,
                        forward: previous < next,
                        toward,
                    });
                }
                previous = next;
            }
        }
    }
    lines
}

fn same_wedge(sides: &[Side], along: DVec3) -> Vec<(usize, usize)> {
    let Some(first) = sides.first() else {
        return Vec::new();
    };
    let right = first.toward.normalize_or_zero();
    let up = along.cross(right);
    let angle = |side: &Side| side.toward.dot(up).atan2(side.toward.dot(right));
    (sides.iter())
        .filter_map(|side| {
            let turn = |other: &Side| {
                let sign = if side.forward { 1.0 } else { -1.0 };
                let delta = ((angle(side) - angle(other)) * sign).rem_euclid(TAU);
                if delta > TAU - 1e-6 { 0.0 } else { delta }
            };
            (sides.iter())
                .filter(|other| other.forward != side.forward)
                .min_by(|a, b| turn(a).total_cmp(&turn(b)))
                .map(|other| (side.polygon, other.polygon))
        })
        .collect()
}

fn join_slivers(parent: &mut [usize], rings: &[Vec<usize>]) {
    let roots: Vec<usize> = (0..rings.len()).map(|i| root(parent, i)).collect();
    let mut faces = vec![0; rings.len()];
    for &root in &roots {
        faces[root] += 1;
    }
    let mut solid_at = BTreeMap::new();
    for (ring, &root) in rings.iter().zip(&roots) {
        if faces[root] >= FEWEST_FACES {
            for &point in ring {
                solid_at.entry(point).or_insert(root);
            }
        }
    }
    for (ring, &sliver) in rings.iter().zip(&roots) {
        if faces[sliver] < FEWEST_FACES
            && let Some(&solid) = ring.iter().find_map(|point| solid_at.get(point))
        {
            parent[sliver] = solid;
        }
    }
}

pub(super) fn split_components(polygons: Vec<Polygon>) -> Vec<Vec<Polygon>> {
    let mut welded = Points::within(TOUCH);
    let rings: Vec<Vec<usize>> = (polygons.iter())
        .map(|polygon| polygon.vertices.iter().map(|&p| welded.weld(p)).collect())
        .collect();
    let mut parent: Vec<usize> = (0..polygons.len()).collect();
    for line in lines(&polygons, &rings, &welded.into_points()).values() {
        for (a, b) in same_wedge(&line.sides, line.along) {
            let (a, b) = (root(&mut parent, a), root(&mut parent, b));
            if a != b {
                parent[b] = a;
            }
        }
    }
    join_slivers(&mut parent, &rings);
    let mut roots: Vec<usize> = Vec::new();
    let mut groups: Vec<Vec<Polygon>> = Vec::new();
    for (i, polygon) in polygons.into_iter().enumerate() {
        let root = root(&mut parent, i);
        if let Some(found) = roots.iter().position(|&r| r == root) {
            groups[found].push(polygon);
        } else {
            roots.push(root);
            groups.push(vec![polygon]);
        }
    }
    groups
}
