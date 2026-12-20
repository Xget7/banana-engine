//! Bounded A* in the horizontal plane at the starting height.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use glam::Vec3;
use rook_dom::Dom;
use rook_physics::Physics;

use super::Agent;
use super::geometry::{Geometry, STEP};

// Creator Hub pathfinding guidance gives a 3,000 stud request limit
// and 20,000 search nodes. Also cap the output of tiny spacing requests.
const MAX_DISTANCE: f32 = 3000.0;
const MAX_NODES: usize = 20_000;
const MAX_WAYPOINTS: usize = 20_000;
const MAX_SIDE: usize = 512;
const SEARCH_RADIUS: f32 = 64.0;

pub(super) fn find_path(
    dom: &mut Dom,
    physics: &mut Physics,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
) -> Option<Vec<Vec3>> {
    if start.distance(finish) > MAX_DISTANCE || (start.y - finish.y).abs() > STEP {
        return None;
    }
    let world = Geometry::read(dom, physics, &[start, finish], agent, SEARCH_RADIUS);
    if !world.clear(start, start) || !world.clear(finish, finish) {
        return None;
    }
    if !world.weighted() && world.clear(start, finish) {
        return space(&[start, finish], agent.waypoint_spacing);
    }
    let grid = Grid::new(start, finish);
    let cells = grid.astar(&world)?;
    let mut points = vec![start];
    for i in 1..cells.len().saturating_sub(1) {
        // Preserve material detours by shortening only collinear runs
        // when crossing the intervening ground could have a higher cost.
        let anchor = *points.last()?;
        let p = grid.position(cells[i]);
        let next = grid.position(cells[i + 1]);
        if (world.weighted() && (p - anchor).cross(next - p).length_squared() > 1e-6)
            || !world.clear(anchor, next)
        {
            points.push(p);
        }
    }
    points.push(finish);
    if !points.windows(2).all(|pair| world.clear(pair[0], pair[1])) {
        return None;
    }
    space(&points, agent.waypoint_spacing)
}

// Integer step counts keep the loop bounded even when a float increment
// would round back to the same value. math.huge leaves only the corners.
fn space(points: &[Vec3], spacing: f32) -> Option<Vec<Vec3>> {
    let mut out = vec![points[0]];
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a == b {
            continue;
        }
        let distance = a.distance(b);
        let segments = ((distance / spacing).ceil() as usize).max(1);
        if segments > MAX_WAYPOINTS - out.len() {
            return None;
        }
        for i in 1..segments {
            out.push(a.lerp(b, i as f32 * spacing / distance));
        }
        out.push(b);
    }
    Some(out)
}

struct Grid {
    start: Vec3,
    finish: Vec3,
    origin: Vec3,
    cell: f32,
    nx: usize,
    nz: usize,
    source: usize,
    goal: usize,
}

impl Grid {
    fn new(start: Vec3, finish: Vec3) -> Self {
        let span = (finish - start).abs() + 2.0 * SEARCH_RADIUS;
        let cell = (span.x.max(span.z) / MAX_SIDE as f32).max(1.0);
        let nx = (span.x / cell).ceil() as usize + 1;
        let nz = (span.z / cell).ceil() as usize + 1;
        let pad = (SEARCH_RADIUS / cell).floor() as usize;
        let sx = if start.x <= finish.x {
            pad
        } else {
            nx - pad - 1
        };
        let sz = if start.z <= finish.z {
            pad
        } else {
            nz - pad - 1
        };
        let origin = start - Vec3::new(sx as f32, 0.0, sz as f32) * cell;
        let delta = (finish - start) / cell;
        let gx = (sx as isize + delta.x.round() as isize).clamp(0, nx as isize - 1) as usize;
        let gz = (sz as isize + delta.z.round() as isize).clamp(0, nz as isize - 1) as usize;
        Self {
            start,
            finish,
            origin,
            cell,
            nx,
            nz,
            source: sz * nx + sx,
            goal: gz * nx + gx,
        }
    }

    fn position(&self, idx: usize) -> Vec3 {
        if idx == self.source {
            return self.start;
        }
        if idx == self.goal {
            return self.finish;
        }
        let (x, z) = (idx % self.nx, idx / self.nx);
        self.origin + self.cell * Vec3::new(x as f32, 0.0, z as f32)
    }

    fn astar(&self, world: &Geometry) -> Option<Vec<usize>> {
        let mut cost = vec![f32::INFINITY; self.nx * self.nz];
        let mut came = vec![usize::MAX; cost.len()];
        let mut heap = BinaryHeap::new();
        cost[self.source] = 0.0;
        heap.push(HeapEntry {
            f: 0.0,
            g: 0.0,
            idx: self.source,
        });
        let mut remaining = MAX_NODES;
        while let Some(entry) = heap.pop() {
            if entry.g > cost[entry.idx] {
                continue;
            }
            if entry.idx == self.goal {
                let mut path = vec![self.goal];
                let mut cur = self.goal;
                while cur != self.source {
                    cur = came[cur];
                    path.push(cur);
                }
                path.reverse();
                return Some(path);
            }
            remaining = remaining.checked_sub(1)?;
            let p = self.position(entry.idx);
            let (x, z) = (entry.idx % self.nx, entry.idx / self.nx);
            for j in z.saturating_sub(1)..=(z + 1).min(self.nz - 1) {
                for i in x.saturating_sub(1)..=(x + 1).min(self.nx - 1) {
                    let idx = j * self.nx + i;
                    if cost[idx] <= entry.g {
                        continue;
                    }
                    let q = self.position(idx);
                    let g = entry.g + p.distance(q) * world.cost(q);
                    if g < cost[idx] && world.clear(p, q) {
                        cost[idx] = g;
                        came[idx] = entry.idx;
                        let h = if world.weighted() {
                            0.0
                        } else {
                            q.distance(self.finish)
                        };
                        heap.push(HeapEntry { f: g + h, g, idx });
                    }
                }
            }
        }
        None
    }
}

/// A min-heap entry: the smallest `f` pops first; `g` detects a stale one.
#[derive(Clone, Copy, PartialEq)]
struct HeapEntry {
    f: f32,
    g: f32,
    idx: usize,
}

impl Eq for HeapEntry {}

impl Ord for HeapEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| other.idx.cmp(&self.idx))
            .then_with(|| other.g.total_cmp(&self.g))
    }
}

impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
