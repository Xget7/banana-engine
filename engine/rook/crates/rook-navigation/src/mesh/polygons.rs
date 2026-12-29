use std::cmp::Reverse;

use glam::{DVec2, IVec2, Vec2, Vec3};
use rustc_hash::{FxHashMap, FxHashSet};

use super::super::geometry::TILE;
use super::REACH;
use super::outline::cross;
use super::raster::Area;

const MAX_VERTICES: usize = 6;
const CLIMB: f32 = 7.0;
const TILE_CELLS: i32 = TILE as i32;
const SLIDE_SLACK: f32 = 0.001;

#[derive(Clone, Debug)]
pub(super) struct Polygon {
    pub(super) tile: IVec2,
    pub(super) corners: Vec<IVec2>,
    pub(super) heights: Vec<i32>,
    pub(super) area: Area,
    pub(super) born: (i32, i32),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Link {
    pub(super) to: usize,
    pub(super) side: u8,
    pub(super) left: IVec2,
    pub(super) right: IVec2,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Hit {
    pub(super) distance: f32,
    pub(super) polygon: usize,
    pub(super) point: Vec2,
}

fn shared_edge(a: &[IVec2], b: &[IVec2]) -> Option<(usize, usize)> {
    let (n, m) = (a.len(), b.len());
    if n + m - 2 > MAX_VERTICES {
        return None;
    }
    let (i, j) = (0..n)
        .flat_map(|i| (0..m).map(move |j| (i, j)))
        .rfind(|&(i, j)| a[i] == b[(j + 1) % m] && a[(i + 1) % n] == b[j])?;
    let convex = cross(a[(i + n - 1) % n], a[i], b[(j + 2) % m]) < 0
        && cross(b[(j + m - 1) % m], b[j], a[(i + 2) % n]) < 0;
    convex.then_some((i, j))
}

#[derive(Clone, Copy)]
pub(super) enum Joining {
    First,
    Shortest,
}

fn mergeable(polygons: &[Vec<IVec2>], joining: Joining) -> Option<(usize, usize, usize, usize)> {
    let mut pairs = (0..polygons.len())
        .flat_map(|i| (i + 1..polygons.len()).map(move |j| (i, j)))
        .filter_map(|(i, j)| shared_edge(&polygons[i], &polygons[j]).map(|(a, b)| (i, j, a, b)));
    match joining {
        Joining::First => pairs.next(),
        Joining::Shortest => pairs.min_by_key(|&(i, _, a, _)| {
            let corners = &polygons[i];
            (corners[(a + 1) % corners.len()] - corners[a])
                .as_i64vec2()
                .length_squared()
        }),
    }
}

pub(super) fn merge(triangles: &[[IVec2; 3]], joining: Joining) -> Vec<Vec<IVec2>> {
    let mut polygons: Vec<Vec<IVec2>> = triangles
        .iter()
        .filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
        .map(|t| t.to_vec())
        .collect();
    while let Some((i, j, a, b)) = mergeable(&polygons, joining) {
        let second = polygons.remove(j);
        let first = &polygons[i];
        let (n, m) = (first.len(), second.len());
        polygons[i] = (0..n - 1)
            .map(|k| first[(a + 1 + k) % n])
            .chain((0..m - 1).map(|k| second[(b + 1 + k) % m]))
            .collect();
    }
    polygons
}

struct Border {
    polygon: usize,
    from: i32,
    to: i32,
}

fn age(side: u8) -> u8 {
    match side {
        3 => 1,
        4 => 2,
        1 => 3,
        2 => 4,
        _ => 0,
    }
}

fn along(point: IVec2, axis: usize) -> i32 {
    if axis == 0 { point.y } else { point.x }
}

pub(super) fn links(polygons: &[Polygon]) -> Vec<Vec<Link>> {
    let mut edges = FxHashMap::<(IVec2, IVec2, IVec2), usize>::default();
    let mut borders = FxHashMap::<(usize, i32), Vec<Border>>::default();
    for (index, polygon) in polygons.iter().enumerate() {
        for (a, b) in polygon.edges() {
            edges.insert((polygon.tile, a, b), index);
            for axis in 0..2 {
                if a[axis] == b[axis] && a[axis].rem_euclid(TILE_CELLS) == 0 {
                    borders.entry((axis, a[axis])).or_default().push(Border {
                        polygon: index,
                        from: along(a, axis),
                        to: along(b, axis),
                    });
                }
            }
        }
    }
    polygons
        .iter()
        .map(|polygon| {
            let mut inner = Vec::new();
            let mut found = Vec::new();
            for (left, right) in polygon.edges() {
                if let Some(&to) = edges.get(&(polygon.tile, right, left)) {
                    inner.push(Link {
                        to,
                        side: 0,
                        left,
                        right,
                    });
                }
                for axis in 0..2 {
                    if left[axis] != right[axis] {
                        continue;
                    }
                    let (from, to) = (along(left, axis), along(right, axis));
                    for other in borders.get(&(axis, left[axis])).into_iter().flatten() {
                        let lo = from.min(to).max(other.from.min(other.to));
                        let hi = from.max(to).min(other.from.max(other.to));
                        if polygons[other.polygon].tile == polygon.tile
                            || lo >= hi
                            || (from < to) == (other.from < other.to)
                        {
                            continue;
                        }
                        let point = |v| {
                            if axis == 0 {
                                IVec2::new(left.x, v)
                            } else {
                                IVec2::new(v, left.y)
                            }
                        };
                        let (first, last) = if from < to { (lo, hi) } else { (hi, lo) };
                        let backward = polygons[other.polygon].tile[axis] < polygon.tile[axis];
                        found.push(Link {
                            to: other.polygon,
                            side: 1 + axis as u8 + 2 * u8::from(backward),
                            left: point(first),
                            right: point(last),
                        });
                    }
                }
            }
            found.reverse();
            found.sort_by_key(|link| Reverse(age(link.side)));
            found.extend(inner);
            found
        })
        .collect()
}

impl Link {
    fn along(&self, a: IVec2, b: IVec2) -> bool {
        let edge = (b - a).as_i64vec2();
        [self.left, self.right].into_iter().all(|end| {
            cross(a, b, end) == 0
                && (0..=edge.length_squared()).contains(&(end - a).as_i64vec2().dot(edge))
        })
    }
}

impl Polygon {
    pub(super) fn admits(&self, height: f32) -> bool {
        f32::from(self.area.clearance) >= height && !self.area.is_barred()
    }

    pub(super) fn edges(&self) -> impl Iterator<Item = (IVec2, IVec2)> + '_ {
        self.corners
            .iter()
            .copied()
            .zip(self.corners.iter().copied().cycle().skip(1))
    }

    fn within(&self, p: Vec2) -> bool {
        let lo = (p - REACH).floor();
        let hi = (p + REACH).floor();
        (0..2).all(|axis| {
            let values = || self.corners.iter().map(|corner| corner[axis] as f32);
            values().any(|v| v >= lo[axis]) && values().any(|v| v <= hi[axis])
        })
    }

    fn contains(&self, p: Vec2) -> bool {
        self.edges().fold(false, |inside, (a, b)| {
            let (a, b) = (a.as_vec2(), b.as_vec2());
            let crossed =
                (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x;
            inside != crossed
        })
    }

    fn boundary(&self, p: Vec2) -> Option<(f32, Vec2)> {
        self.edges()
            .map(|(a, b)| closest_on(p, a, b))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

fn fan_height(corners: &[IVec2], heights: &[i32], point: Vec2) -> Option<f32> {
    let weights = |second: usize| {
        let [a, b, c] = [0, second, second + 1].map(|at| corners[at].as_vec2());
        let area = (b - a).perp_dot(c - a);
        let to_second = (point - a).perp_dot(c - a) / area;
        let to_third = (b - a).perp_dot(point - a) / area;
        [1.0 - to_second - to_third, to_second, to_third]
    };
    let least = |weights: [f32; 3]| weights.into_iter().fold(f32::INFINITY, f32::min);
    let second = (1..corners.len().checked_sub(1)?)
        .filter(|&second| cross(corners[0], corners[second], corners[second + 1]) != 0)
        .max_by(|&a, &b| least(weights(a)).total_cmp(&least(weights(b))))?;
    let [first, near, far] = weights(second);
    Some(
        first * heights[0] as f32
            + near * heights[second] as f32
            + far * heights[second + 1] as f32,
    )
}

impl Polygon {
    pub(super) fn meets(&self, point: Vec2) -> Option<f32> {
        if !self.within(point) {
            return None;
        }
        let distance = if self.contains(point) {
            0.0
        } else {
            self.boundary(point)?.0
        };
        (distance < SLIDE_SLACK).then_some(distance)
    }

    pub(super) fn height_at(&self, point: Vec2) -> Option<f32> {
        fan_height(&self.corners, &self.heights, point)
    }

    pub(super) fn raised(&self, point: Vec2, rise: impl Fn(IVec2) -> i32) -> f32 {
        let heights: Vec<i32> = self.corners.iter().map(|&at| rise(at)).collect();
        if heights.iter().all(|&height| height == 0) {
            return 0.0;
        }
        fan_height(&self.corners, &heights, point).unwrap_or_default()
    }
}

pub(super) fn height(
    polygons: &[Polygon],
    point: Vec2,
    corner: impl Fn(IVec2) -> i32,
) -> Option<f32> {
    let polygon = polygons
        .iter()
        .filter_map(|polygon| Some((polygon.meets(point)?, polygon)))
        .min_by(|a, b| a.0.total_cmp(&b.0))?
        .1;
    let heights: Vec<i32> = polygon.corners.iter().map(|&at| corner(at)).collect();
    if heights.iter().all(|&height| height == 0) {
        return None;
    }
    fan_height(&polygon.corners, &heights, point)
}

pub(super) fn above(rise: f32) -> f32 {
    let excess = (rise.abs() - CLIMB).max(0.0);
    excess * excess
}

fn closest_on(p: Vec2, a: IVec2, b: IVec2) -> (f32, Vec2) {
    let (a, b) = (a.as_vec2(), b.as_vec2());
    let d = b - a;
    let length = d.length_squared();
    let mut t = d.dot(p - a);
    if length > 0.0 {
        t /= length;
    }
    let near = a + d * t.clamp(0.0, 1.0);
    (near.distance_squared(p), near)
}

pub(super) fn slide(
    polygons: &[Polygon],
    links: &[Vec<Link>],
    start: usize,
    from: DVec2,
    to: DVec2,
    height: f32,
) -> DVec2 {
    let (origin, goal) = (from.as_vec2(), to.as_vec2());
    let middle = origin.lerp(goal, 0.5);
    let radius = origin.distance(goal) * 0.5 + SLIDE_SLACK;
    let mut best = (f32::INFINITY, origin);
    let mut visited = vec![start];
    let mut next = 0;
    while let Some(&index) = visited.get(next) {
        next += 1;
        let polygon = &polygons[index];
        if polygon.contains(goal) {
            return to;
        }
        for (a, b) in polygon.edges() {
            let mut wall = true;
            for link in &links[index] {
                if !link.along(a, b) || !polygons[link.to].admits(height) {
                    continue;
                }
                wall = false;
                if !visited.contains(&link.to) && closest_on(middle, a, b).0 <= radius * radius {
                    visited.push(link.to);
                }
            }
            if wall {
                let near = closest_on(goal, a, b);
                if near.0 < best.0 {
                    best = near;
                }
            }
        }
    }
    best.1.as_dvec2()
}

fn chain(corners: &[IVec2], entry: (usize, IVec2), exit: (usize, IVec2)) -> Vec<IVec2> {
    let n = corners.len();
    let steps = (exit.0 + n - entry.0 - 1) % n + 1;
    let mut chain = vec![entry.1];
    chain.extend((1..=steps).map(|step| corners[(entry.0 + step) % n]));
    chain.push(exit.1);
    chain.dedup();
    chain
}

fn sides(polygon: &Polygon, entry: &Link, exit: &Link) -> Option<[Vec<IVec2>; 2]> {
    let ends = |link: &Link| {
        let (edge, (corner, _)) = polygon
            .edges()
            .enumerate()
            .find(|&(_, (a, b))| link.along(a, b))?;
        let reach = |end: IVec2| (end - corner).as_i64vec2().length_squared();
        Some(if reach(link.left) < reach(link.right) {
            (edge, link.left, link.right)
        } else {
            (edge, link.right, link.left)
        })
    };
    let (entered, entry_near, entry_far) = ends(entry)?;
    let (left, exit_near, exit_far) = ends(exit)?;
    (entered != left).then(|| {
        [
            chain(&polygon.corners, (entered, entry_far), (left, exit_near)),
            chain(&polygon.corners, (left, exit_far), (entered, entry_near)),
        ]
    })
}

pub(super) fn clearance(
    polygon: &Polygon,
    links: &[Link],
    entry: &Link,
    exit: &Link,
    walled: impl Fn(IVec2) -> bool,
) -> f32 {
    let Some([one, other]) = sides(polygon, entry, exit) else {
        return f32::INFINITY;
    };
    let solid =
        |a: IVec2, b: IVec2| walled(a) && walled(b) && !links.iter().any(|link| link.along(a, b));
    let mut least = f32::INFINITY;
    for (corners, facing) in [(&one, &other), (&other, &one)] {
        for wall in facing.windows(2).filter(|wall| solid(wall[0], wall[1])) {
            for &corner in corners.iter().filter(|&&corner| walled(corner)) {
                let (distance, near) = closest_on(corner.as_vec2(), wall[0], wall[1]);
                if near != wall[0].as_vec2() && near != wall[1].as_vec2() {
                    least = least.min(distance);
                }
            }
        }
    }
    least.sqrt()
}

pub(super) fn holding(
    polygons: &[Polygon],
    order: &[usize],
    cells: &FxHashSet<IVec2>,
    height: f32,
    reach: f32,
) -> FxHashMap<IVec2, usize> {
    let mut found = FxHashMap::<IVec2, (f32, usize)>::default();
    for &index in order {
        let polygon = &polygons[index];
        if !polygon.admits(height) {
            continue;
        }
        let Some(&first) = polygon.corners.first() else {
            continue;
        };
        let (lo, hi) =
            (polygon.corners.iter()).fold((first, first), |(lo, hi), &c| (lo.min(c), hi.max(c)));
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let cell = IVec2::new(x, y);
                if !cells.contains(&cell) {
                    continue;
                }
                let p = cell.as_vec2() + 0.5;
                let distance = if polygon.contains(p) {
                    above(0.0)
                } else {
                    let Some((flat, _)) = polygon.boundary(p) else {
                        continue;
                    };
                    flat
                };
                if distance < reach && found.get(&cell).is_none_or(|&(best, _)| distance < best) {
                    found.insert(cell, (distance, index));
                }
            }
        }
    }
    found
        .into_iter()
        .map(|(cell, (_, index))| (cell, index))
        .collect()
}

pub(super) fn nearest(
    polygons: &[Polygon],
    order: &[usize],
    top: f32,
    query: Vec3,
    height: f32,
) -> Option<Hit> {
    let p = Vec2::new(query.x, query.z);
    let rise = query.y - top;
    let mut best: Option<Hit> = None;
    for &index in order {
        let polygon = &polygons[index];
        if !polygon.admits(height) || !polygon.within(p) {
            continue;
        }
        let (distance, point) = if polygon.contains(p) {
            (above(rise), p)
        } else {
            let (flat, point) = polygon.boundary(p)?;
            (flat + rise * rise, point)
        };
        if best.is_none_or(|hit| distance < hit.distance) {
            best = Some(Hit {
                distance,
                polygon: index,
                point,
            });
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::super::outline::triangulate;
    use super::*;

    #[test]
    fn a_merged_polygon_gives_the_heights_studio_gave_between_its_corners() {
        let corners = [(49, 20), (13, 19), (12, 21), (12, 41), (53, 41), (52, 21)];
        let outline = corners.map(|(x, z)| IVec2::new(x, z));
        let raised = [outline[0], outline[3]];
        let merged = merge(&triangulate(&outline), Joining::Shortest);
        let [polygon] = &merged[..] else {
            panic!("{} polygons", merged.len());
        };
        let heights: Vec<i32> = (polygon.iter())
            .map(|corner| i32::from(raised.contains(corner)))
            .collect();
        for (x, z, studio) in [
            (14.0, 32.0, 0.63),
            (49.99, 32.0, 0.06),
            (43.97, 23.0, 0.95),
            (34.97, 33.65, 0.43),
        ] {
            let height = fan_height(polygon, &heights, Vec2::new(x, z)).expect("a height");
            assert!((height - studio).abs() < 0.0125, "{x} {z}: {height}");
        }
    }
}
