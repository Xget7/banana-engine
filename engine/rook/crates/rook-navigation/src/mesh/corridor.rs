use std::hash::Hash;

use glam::{DVec2, IVec2, Vec2, Vec3};
use rustc_hash::FxHashMap;

const HEURISTIC: f32 = 0.999;
const TOUCHING: f64 = 1e-6;
const REVERSAL: f64 = -1e-9;
const STRAIGHT: f64 = 1e-12;
const END_SLACK: f32 = 1e-4;

#[derive(Clone, Copy, Debug)]
pub(super) struct Portal {
    pub(super) left: IVec2,
    pub(super) right: IVec2,
    pub(super) to: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Corner {
    pub(super) at: DVec2,
    pub(super) polygon: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Step<K, V> {
    pub(super) key: K,
    pub(super) via: V,
    pub(super) at: Vec3,
    pub(super) weight: f32,
}

#[derive(Clone, Copy, Debug)]
struct Node<K, V> {
    position: Vec3,
    cost: f32,
    total: f32,
    parent: Option<(K, V)>,
}

struct Queue<K>(Vec<(f32, K)>);

impl<K: Copy + Eq> Queue<K> {
    fn rise(&mut self, mut at: usize) {
        while at > 0 {
            let parent = (at - 1) / 2;
            if self.0[parent].0 <= self.0[at].0 {
                break;
            }
            self.0.swap(parent, at);
            at = parent;
        }
    }

    fn put(&mut self, total: f32, key: K) {
        let queued = self.0.iter().position(|&(_, queued)| queued == key);
        let at = queued.unwrap_or(self.0.len());
        if queued.is_some() {
            self.0[at].0 = total;
        } else {
            self.0.push((total, key));
        }
        self.rise(at);
    }

    fn pop(&mut self) -> Option<K> {
        if self.0.is_empty() {
            return None;
        }
        let (_, key) = self.0.swap_remove(0);
        let mut at = 0;
        while let Some(&(left, _)) = self.0.get(2 * at + 1) {
            let right = self.0.get(2 * at + 2);
            let child = 2 * at + 1 + usize::from(right.is_some_and(|&(right, _)| left > right));
            self.0.swap(at, child);
            at = child;
        }
        self.rise(at);
        Some(key)
    }
}

fn distance(a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    (d.x * d.x + d.y * d.y).sqrt()
}

pub(super) fn cheapest<K: Copy + Eq + Hash, V: Copy>(
    start: (K, Vec3),
    finish: Vec3,
    least: f32,
    arrival: impl Fn(K) -> Option<f32>,
    steps: impl Fn(K, Option<(K, V)>) -> Vec<Step<K, V>>,
) -> Option<Vec<(V, K)>> {
    let (first, position) = start;
    let ahead = HEURISTIC * least;
    let total = position.distance(finish) * ahead;
    let mut nodes = FxHashMap::<K, Node<K, V>>::default();
    nodes.insert(
        first,
        Node {
            position,
            cost: 0.0,
            total,
            parent: None,
        },
    );
    let mut open = Queue(vec![(total, first)]);
    while let Some(key) = open.pop() {
        let node = *nodes.get(&key)?;
        if arrival(key).is_some() {
            let mut route = Vec::new();
            let mut at = key;
            while let Some((from, via)) = nodes.get(&at)?.parent {
                route.push((via, at));
                at = from;
            }
            route.reverse();
            return Some(route);
        }
        for step in steps(key, node.parent) {
            let known = nodes.get(&step.key).copied();
            let position = known.map_or(step.at, |seen| seen.position);
            let mut cost = node.cost + node.position.distance(position) * step.weight;
            let rest = position.distance(finish);
            let total = if let Some(weight) = arrival(step.key) {
                cost += rest * weight;
                cost
            } else {
                cost + rest * ahead
            };
            if known.is_some_and(|seen| total >= seen.total) {
                continue;
            }
            nodes.insert(
                step.key,
                Node {
                    position,
                    cost,
                    total,
                    parent: Some((key, step.via)),
                },
            );
            open.put(total, step.key);
        }
    }
    None
}

fn area(a: DVec2, b: DVec2, c: DVec2) -> f64 {
    (c.x - a.x) * (b.y - a.y) - (b.x - a.x) * (c.y - a.y)
}

fn touches(p: DVec2, a: DVec2, b: DVec2) -> bool {
    let d = b - a;
    let length = d.length_squared();
    let t = if length > 0.0 {
        ((p - a).dot(d) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + d * t).distance_squared(p) < TOUCHING
}

pub(super) fn corners(start: Corner, finish: Corner, portals: &[Portal]) -> Vec<Corner> {
    let mut gates: Vec<(DVec2, DVec2, usize)> = portals
        .iter()
        .map(|portal| (portal.left.as_dvec2(), portal.right.as_dvec2(), portal.to))
        .collect();
    gates.push((finish.at, finish.at, finish.polygon));
    let mut route = vec![start];
    let turn = |route: &mut Vec<Corner>, corner: Corner| {
        if corner.at != start.at
            && corner.at != finish.at
            && route.last().is_none_or(|last| last.at != corner.at)
        {
            route.push(corner);
        }
    };
    let (mut apex, mut left, mut right) = (start.at, start, start);
    let (mut after_left, mut after_right) = (0, 0);
    let mut i = 0;
    while let Some(&(next_left, next_right, polygon)) = gates.get(i) {
        if i == 0 && touches(start.at, next_left, next_right) {
            i += 1;
            continue;
        }
        if area(apex, right.at, next_right) <= 0.0 {
            if apex == right.at || area(apex, left.at, next_right) > 0.0 {
                right = Corner {
                    at: next_right,
                    polygon,
                };
                after_right = i + 1;
            } else {
                turn(&mut route, left);
                (apex, right) = (left.at, left);
                i = after_left;
                after_right = after_left;
                continue;
            }
        }
        if area(apex, left.at, next_left) >= 0.0 {
            if apex == left.at || area(apex, right.at, next_left) <= 0.0 {
                left = Corner {
                    at: next_left,
                    polygon,
                };
                after_left = i + 1;
            } else {
                turn(&mut route, right);
                (apex, left) = (right.at, right);
                i = after_right;
                after_left = after_right;
                continue;
            }
        }
        i += 1;
    }
    route.push(finish);
    route
}

pub(super) fn displace(
    corners: &[Corner],
    clearance: f64,
    walkable: impl Fn(DVec2) -> bool,
    slide: impl Fn(Corner, DVec2) -> DVec2,
) -> Vec<Corner> {
    let mut route = Vec::with_capacity(corners.len());
    route.extend(corners.first().copied());
    let shift = |corner: Corner, heading: DVec2, side: f64| {
        let moved = corner.at + heading.perp() * clearance * side;
        if walkable(moved) {
            return moved;
        }
        let halfway = (corner.at + slide(corner, moved)) * 0.5;
        if walkable(halfway) {
            halfway
        } else {
            corner.at
        }
    };
    let shifted = |corner, heading, side| Corner {
        at: shift(corner, heading, side),
        ..corner
    };
    for step in corners.windows(3) {
        let (from, corner, to) = (step[0].at, step[1], step[2].at);
        let arriving = (corner.at - from).normalize_or_zero();
        let leaving = (to - corner.at).normalize_or_zero();
        let turn = arriving.perp_dot(leaving);
        let side = if turn <= STRAIGHT { 1.0 } else { -1.0 };
        let heading = (arriving + leaving).normalize_or_zero();
        if arriving.dot(leaving) < REVERSAL {
            route.push(shifted(corner, arriving, side));
            route.push(shifted(corner, heading, side));
            route.push(shifted(corner, leaving, side));
        } else {
            route.push(shifted(corner, heading, side));
        }
    }
    if corners.len() > 1 {
        route.extend(corners.last().copied());
    }
    route
}

pub(super) fn subdivide(
    corners: &[Vec2],
    spacing: f32,
    limit: usize,
    walkable: impl Fn(Vec2) -> bool,
    height: impl Fn(Vec2) -> f32,
) -> Option<Vec<Vec2>> {
    let mut route = Vec::with_capacity(corners.len());
    route.extend(corners.first().copied());
    for pair in corners.windows(2) {
        let (mut at, to) = (pair[0], pair[1]);
        let end = height(to);
        let mut steps = 0;
        loop {
            let flat = distance(at, to);
            if flat <= spacing + END_SLACK {
                break;
            }
            at += (to - at) * (spacing / flat.hypot(end - height(at)));
            steps += 1;
            if steps > limit || route.len() > limit {
                return None;
            }
            if !walkable(at) {
                break;
            }
            route.push(at);
        }
        route.push(to);
    }
    (route.len() <= limit).then_some(route)
}
