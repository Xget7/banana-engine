use std::cmp::Ordering;

use glam::IVec2;

use super::raster::{Area, Grid, Window};
use super::regions::{BORDER_REGION, Regions};

const SIMPLIFY_ERROR: f32 = 0.5;
pub(super) const NEIGHBORS: [IVec2; 4] = [
    IVec2::new(-1, 0),
    IVec2::new(0, 1),
    IVec2::new(1, 0),
    IVec2::new(0, -1),
];
const CORNERS: [IVec2; 4] = [
    IVec2::new(0, 1),
    IVec2::new(1, 1),
    IVec2::new(1, 0),
    IVec2::new(0, 0),
];

#[derive(Clone, Copy, Debug)]
struct Vertex {
    at: IVec2,
    beyond: u32,
    border: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Rim {
    pub(super) at: IVec2,
    pub(super) height: i32,
    pub(super) splits: bool,
}

pub(super) fn cross(a: IVec2, b: IVec2, c: IVec2) -> i64 {
    let (u, v) = ((b - a).as_i64vec2(), (c - a).as_i64vec2());
    u.x * v.y - v.x * u.y
}

fn order(a: IVec2, b: IVec2) -> Ordering {
    a.x.cmp(&b.x).then(a.y.cmp(&b.y))
}

fn rim(regions: &Regions, tile: Window, cell: IVec2, side: usize) -> Rim {
    let field = regions.field;
    let next = (side + 1) % 4;
    let label = |cell: IVec2| (regions.label(tile, cell), regions.field.areas.get(cell));
    let mut height = field.height(cell);
    let mut around = [
        label(cell),
        Default::default(),
        Default::default(),
        Default::default(),
    ];
    let mut alone = true;
    for (slot, first, second) in [(1, side, next), (3, next, side)] {
        let beside = cell + NEIGHBORS[first];
        if !field.joins(cell, beside) {
            continue;
        }
        alone = false;
        around[slot] = label(beside);
        height = height.max(field.height(beside));
        let across = beside + NEIGHBORS[second];
        if field.joins(beside, across) {
            around[2] = label(across);
            height = height.max(field.height(across));
        }
    }
    if alone {
        height = (NEIGHBORS.into_iter())
            .map(|step| cell + step)
            .filter(|&beside| field.joins(cell, beside))
            .map(|beside| field.height(beside))
            .fold(height, i32::max);
    }
    let border = |(region, _): (u32, Area)| region & BORDER_REGION != 0;
    let inner = |(region, _): (u32, Area)| region != 0 && region & BORDER_REGION == 0;
    let splits = (0..4).any(|i| {
        let [a, b, c, d] = [0, 1, 2, 3].map(|step| around[(i + step) % 4]);
        border(a) && a == b && inner(c) && inner(d) && c.1 == d.1
    });
    Rim {
        at: cell + CORNERS[side],
        height,
        splits,
    }
}

fn trace(
    regions: &Regions,
    tile: Window,
    visited: &mut Grid<u8>,
    start: IVec2,
    side: usize,
    rims: &mut Vec<Rim>,
) -> Vec<Vertex> {
    let region = regions.ids.get(start);
    let (mut cell, mut dir) = (start, side);
    let mut points = Vec::new();
    loop {
        let next = cell + NEIGHBORS[dir];
        let beyond = regions.beyond(tile, cell, next);
        if beyond == region {
            cell = next;
            dir = (dir + 3) % 4;
        } else {
            visited.set(cell, visited.get(cell) | (1 << dir));
            rims.push(rim(regions, tile, cell, dir));
            points.push(Vertex {
                at: cell + CORNERS[dir],
                beyond,
                border: beyond != 0
                    && regions.field.areas.get(next) != regions.field.areas.get(cell),
            });
            dir = (dir + 1) % 4;
        }
        if (cell, dir) == (start, side) {
            return points;
        }
    }
}

fn deviation(p: IVec2, a: IVec2, b: IVec2, origin: IVec2) -> f32 {
    let (p, a, b) = (p - origin, a - origin, b - origin);
    let d = (b - a).as_vec2();
    let length = d.x * d.x + d.y * d.y;
    let to = (p - a).as_vec2();
    let mut t = d.x * to.x + d.y * to.y;
    if length > 0.0 {
        t /= length;
    }
    let t = t.clamp(0.0, 1.0);
    let x = a.x as f32 + t * d.x - p.x as f32;
    let y = a.y as f32 + t * d.y - p.y as f32;
    x * x + y * y
}

fn extremes(points: &[Vertex]) -> [usize; 2] {
    let (mut lo, mut hi) = (0, 0);
    for (i, point) in points.iter().enumerate() {
        if order(point.at, points[lo].at) == Ordering::Less {
            lo = i;
        }
        if order(point.at, points[hi].at) == Ordering::Greater {
            hi = i;
        }
    }
    [lo, hi]
}

fn simplify(points: &[Vertex], origin: IVec2) -> Vec<IVec2> {
    let n = points.len();
    let mut kept: Vec<usize> = (0..n)
        .filter(|&i| {
            let next = points[(i + 1) % n];
            (points[i].beyond, points[i].border) != (next.beyond, next.border)
        })
        .collect();
    if kept.is_empty() {
        kept.extend(extremes(points));
    }
    let mut i = 0;
    while i < kept.len() {
        let from = kept[i];
        let to = kept[(i + 1) % kept.len()];
        let forward = order(points[to].at, points[from].at) == Ordering::Greater;
        let (a, b, step) = if forward {
            (from, to, 1)
        } else {
            (to, from, n - 1)
        };
        let mut at = (a + step) % n;
        let mut worst = (0.0, None);
        if points[at].beyond == 0 || points[at].border {
            while at != b {
                let error = deviation(points[at].at, points[a].at, points[b].at, origin);
                if error > worst.0 {
                    worst = (error, Some(at));
                }
                at = (at + step) % n;
            }
        }
        match worst {
            (error, Some(index)) if error > SIMPLIFY_ERROR * SIMPLIFY_ERROR => {
                kept.insert(i + 1, index);
            }
            _ => i += 1,
        }
    }
    let mut outline: Vec<IVec2> = kept.into_iter().map(|i| points[i].at).collect();
    outline.dedup();
    while outline.len() > 1 && outline.first() == outline.last() {
        outline.pop();
    }
    outline
}

fn doubled_area(outline: &[IVec2]) -> i64 {
    let origin = IVec2::ZERO;
    outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(&a, &b)| cross(origin, a, b))
        .sum()
}

pub(super) fn outlines(
    regions: &Regions,
    cells: &[IVec2],
    tile: Window,
    origin: IVec2,
) -> Option<(Vec<IVec2>, Vec<Rim>)> {
    let mut rims = Vec::new();
    let mut visited = Grid::<u8>::new(regions.ids.window);
    let mut outer = None;
    let mut holes = Vec::new();
    for &cell in cells {
        let region = regions.ids.get(cell);
        for (side, &step) in NEIGHBORS.iter().enumerate() {
            if regions.beyond(tile, cell, cell + step) == region
                || visited.get(cell) & (1 << side) != 0
            {
                continue;
            }
            let outline = simplify(
                &trace(regions, tile, &mut visited, cell, side, &mut rims),
                origin,
            );
            if outline.len() < 3 {
                continue;
            }
            if doubled_area(&outline) < 0 {
                if outer.replace(outline).is_some() {
                    return None;
                }
            } else {
                holes.push(outline);
            }
        }
    }
    Some((bridge(outer?, holes)?, rims))
}

fn left(a: IVec2, b: IVec2, c: IVec2) -> bool {
    cross(a, b, c) < 0
}

fn left_on(a: IVec2, b: IVec2, c: IVec2) -> bool {
    cross(a, b, c) <= 0
}

fn between(a: IVec2, b: IVec2, c: IVec2) -> bool {
    if cross(a, b, c) != 0 {
        return false;
    }
    if a.x == b.x {
        (a.y <= c.y && c.y <= b.y) || (a.y >= c.y && c.y >= b.y)
    } else {
        (a.x <= c.x && c.x <= b.x) || (a.x >= c.x && c.x >= b.x)
    }
}

fn crosses_properly(a: IVec2, b: IVec2, c: IVec2, d: IVec2) -> bool {
    let sides = [
        cross(a, b, c),
        cross(a, b, d),
        cross(c, d, a),
        cross(c, d, b),
    ];
    !sides.contains(&0) && (sides[0] < 0) != (sides[1] < 0) && (sides[2] < 0) != (sides[3] < 0)
}

fn intersects(a: IVec2, b: IVec2, c: IVec2, d: IVec2) -> bool {
    crosses_properly(a, b, c, d)
        || between(a, b, c)
        || between(a, b, d)
        || between(c, d, a)
        || between(c, d, b)
}

fn crosses(outline: &[IVec2], skip: Option<usize>, a: IVec2, b: IVec2) -> bool {
    let n = outline.len();
    (0..n).any(|i| {
        let j = (i + 1) % n;
        if skip == Some(i) || skip == Some(j) {
            return false;
        }
        let (c, d) = (outline[i], outline[j]);
        ![c, d].contains(&a) && ![c, d].contains(&b) && intersects(a, b, c, d)
    })
}

fn opens_toward(outline: &[IVec2], i: usize, target: IVec2, touching: bool) -> bool {
    let n = outline.len();
    let (before, at, after) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
    if !left_on(before, at, after) {
        return !(left_on(at, target, after) && left_on(target, at, before));
    }
    if touching {
        left_on(at, target, before) && left_on(target, at, after)
    } else {
        left(at, target, before) && left(target, at, after)
    }
}

fn bridge(mut outer: Vec<IVec2>, mut holes: Vec<Vec<IVec2>>) -> Option<Vec<IVec2>> {
    let leftmost =
        |hole: &[IVec2]| (0..hole.len()).min_by(|&a, &b| order(hole[a], hole[b]).then(a.cmp(&b)));
    holes.sort_by(|a, b| match (leftmost(a), leftmost(b)) {
        (Some(i), Some(j)) => order(a[i], b[j]),
        _ => Ordering::Equal,
    });
    for (h, hole) in holes.iter().enumerate() {
        let first = leftmost(hole)?;
        let (from, to) = (0..hole.len()).find_map(|k| {
            let from = (first + k) % hole.len();
            let corner = hole[from];
            let mut targets: Vec<usize> = (0..outer.len())
                .filter(|&i| opens_toward(&outer, i, corner, true))
                .collect();
            targets.sort_by_key(|&i| (outer[i] - corner).as_i64vec2().length_squared());
            targets
                .into_iter()
                .find(|&i| {
                    !crosses(&outer, Some(i), outer[i], corner)
                        && !holes[h..]
                            .iter()
                            .any(|other| crosses(other, None, outer[i], corner))
                })
                .map(|to| (from, to))
        })?;
        let (n, m) = (outer.len(), hole.len());
        outer = (0..=m)
            .map(|k| hole[(from + k) % m])
            .chain((0..=n).map(|k| outer[(to + k) % n]))
            .collect();
    }
    Some(outer)
}

fn clips(ring: &[IVec2], i: usize, loose: bool) -> bool {
    let n = ring.len();
    let j = (i + 2) % n;
    let (from, to) = (ring[i], ring[j]);
    let hits = if loose { crosses_properly } else { intersects };
    opens_toward(ring, i, to, loose)
        && !(0..n).any(|k| {
            let next = (k + 1) % n;
            let edge = [ring[k], ring[next]];
            ![k, next].contains(&i)
                && ![k, next].contains(&j)
                && !edge.contains(&from)
                && !edge.contains(&to)
                && hits(from, to, edge[0], edge[1])
        })
}

fn shortest(ring: &[IVec2], loose: bool) -> Option<usize> {
    let n = ring.len();
    let reach = if loose { 3 } else { 2 };
    (0..n).filter(|&i| clips(ring, i, loose)).min_by_key(|&i| {
        (ring[(i + reach) % n] - ring[i])
            .as_i64vec2()
            .length_squared()
    })
}

pub(super) fn triangulate(outline: &[IVec2]) -> Vec<[IVec2; 3]> {
    let mut ring = outline.to_vec();
    let mut triangles = Vec::with_capacity(ring.len().saturating_sub(2));
    while ring.len() > 3 {
        let Some(i) = shortest(&ring, false).or_else(|| shortest(&ring, true)) else {
            return triangles;
        };
        let n = ring.len();
        let ear = (i + 1) % n;
        triangles.push([ring[i], ring[ear], ring[(i + 2) % n]]);
        ring.remove(ear);
    }
    if let [a, b, c] = ring[..] {
        triangles.push([a, b, c]);
    }
    triangles
}
