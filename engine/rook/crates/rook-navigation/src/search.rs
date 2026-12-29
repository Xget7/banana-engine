//! Bounded A* in the horizontal plane at the starting height.

mod endpoints;
mod obstacles;
mod transition;

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use glam::{Vec2, Vec3, Vec3Swizzles};
#[cfg(test)]
use rook_dom::Dom;
#[cfg(test)]
use rook_physics::Physics;
use rook_physics::TerrainChunk;

use super::geometry::{Geometry, NavSnapshot, Support};
use super::mesh::{self, MeshCache};
use super::{Action, Agent, JUMP, links};

pub(super) struct Route {
    pub(super) points: Vec<Vec3>,
    pub(super) supports: Vec<Option<Support>>,
    pub(super) actions: Vec<Action>,
    pub(super) cost: f32,
}

// Creator Hub pathfinding guidance gives a 3,000 stud request limit
// and 20,000 search nodes. Also cap the output of tiny spacing requests.
const MAX_DISTANCE: f32 = 3000.0;
const MAX_NODES: usize = 20_000;
pub(super) const MAX_WAYPOINTS: usize = 20_000;
const VERTICAL_LIMIT: f32 = 65_536.0;
const SPACING_SLACK: f32 = 1e-4;
const MAX_SIDE: usize = 512;
const SEARCH_RADIUS: f32 = 64.0;
const TAUT_GAIN: f32 = 1e-3;
const TRIANGLE_SLACK: f32 = 1e-2;
const COORD_EPSILON: f32 = 1e-4;

pub(super) fn find_path_snapshot(
    snapshot: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
    tallest: f32,
    cache: &MeshCache,
    terrain: &[TerrainChunk],
) -> Option<Route> {
    if !start.is_finite()
        || !finish.is_finite()
        || start == finish
        || start.distance(finish) > MAX_DISTANCE
    {
        return None;
    }
    let grounded = Agent {
        can_jump: false,
        ..agent.clone()
    };
    let agent = if agent.rate(JUMP).is_finite() {
        agent
    } else {
        &grounded
    };
    let kept = snapshot.keep_to_allowed([start, finish], agent);
    let moved = kept.is_some();
    let (snapshot, [start, finish], left) = match &kept {
        Some((view, ends, left)) => (view, *ends, *left),
        None => (snapshot, [start, finish], [None; 2]),
    };
    let walled = snapshot.walled(agent);
    let walk = |from: Vec3, facing: Option<Vec3>, to: Vec3| {
        if from.distance(to) > MAX_DISTANCE {
            return None;
        }
        let over_terrain = |supported| {
            mesh::find_ground_route(snapshot, terrain, from, to, agent, cache, supported)
        };
        let found = |outcome| match outcome {
            mesh::Outcome::Found(route) => Some(route),
            mesh::Outcome::Blocked | mesh::Outcome::Unsupported => None,
        };
        if let Some(outcome) = over_terrain(true) {
            return found(outcome);
        }
        let by_parts = || {
            let by_grid = || grid_route(snapshot, &walled, from, to, agent, tallest, cache);
            match mesh::find_route(snapshot, (from, facing), to, agent, tallest, cache) {
                mesh::Outcome::Found(route) => Some(route),
                mesh::Outcome::Blocked => None,
                mesh::Outcome::Unsupported => by_grid(),
            }
        };
        let route = by_parts();
        if mesh::on_ground(cache, snapshot, terrain, &[from, to], false) != Some(true) {
            return route.or_else(|| {
                (terrain.is_empty())
                    .then(|| mesh::find_ramp_route(snapshot, from, to, agent, cache))
                    .flatten()
            });
        }
        let clear = |route: &Route| {
            mesh::cut_by_terrain(cache, terrain, &route.points, agent.height)
                .is_some_and(|cut| !cut.contains(&true))
        };
        route
            .filter(clear)
            .or_else(|| over_terrain(false).and_then(found))
    };
    let mut route = if snapshot.links().is_empty() {
        walk(start, None, finish)
    } else {
        let choose = |crossings: &[mesh::Crossing]| {
            let ends = crossings.iter().flat_map(|each| each.ends);
            let points: Vec<Vec3> = ends.chain([start, finish]).collect();
            (mesh::on_ground(cache, snapshot, terrain, &points, false) == Some(false))
                .then(|| {
                    let ends = [start, finish];
                    mesh::choose_crossings(snapshot, ends, crossings, agent, tallest, cache)
                })
                .flatten()
        };
        links::find_route(snapshot, start, finish, agent, choose, walk)
    }?;
    if moved {
        for (point, support) in route.points.iter_mut().zip(&route.supports) {
            if support.as_ref().is_some_and(|support| {
                support.shaped.is_none() && (support.top - point.y).abs() < 1e-3
            }) {
                point.y = (point.y - 1e-3).ceil();
            }
        }
    }
    let ends = [0, route.points.len().saturating_sub(1)];
    for (index, edge) in ends.into_iter().zip(left) {
        let Some(edge) = edge else {
            continue;
        };
        *route.points.get_mut(index)? = edge;
        if let Some(Some(support)) = route.supports.get_mut(index) {
            support.top = edge.y;
            support.shaped = None;
        }
    }
    route
        .points
        .iter()
        .all(|point| point.y.abs() <= VERTICAL_LIMIT)
        .then_some(route)
}

fn grid_route(
    plain: &NavSnapshot,
    snapshot: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
    tallest: f32,
    cache: &MeshCache,
) -> Option<Route> {
    let (original_world, ground) =
        Geometry::read_supported_snapshot(snapshot, start, finish, agent, SEARCH_RADIUS)?;
    let plan = endpoints::plan_snapshot(snapshot, start, finish, ground, agent)?;
    if let Some(raised) = plan.raised {
        return transition::find_route(
            snapshot,
            start,
            finish,
            ground,
            &original_world,
            &raised,
            agent,
        );
    }
    let ground = plan.top.unwrap_or(ground);
    if let Some(obstacle) = plan.obstacle {
        let points: Vec<Vec3> = obstacle
            .points
            .iter()
            .map(|point| Vec3::new(point.x, ground, point.y))
            .collect();
        let mut supports = Vec::with_capacity(points.len());
        for &point in &points {
            supports.push(original_world.support(point));
        }
        if supports.iter().any(Option::is_none) {
            return None;
        }
        let mut actions = vec![Action::Walk; points.len()];
        if let Some(index) = obstacle.jump_index {
            let slot = actions.get_mut(index)?;
            *slot = Action::Jump;
        }
        let cost = path_length(&points);
        return Some(Route {
            points,
            supports,
            actions,
            cost,
        });
    }
    let start_floor = Vec3::new(plan.start.point.x, ground, plan.start.point.y);
    let finish_floor = Vec3::new(plan.finish.point.x, ground, plan.finish.point.y);
    if !start_floor.is_finite()
        || !finish_floor.is_finite()
        || start_floor.distance(finish_floor) > MAX_DISTANCE
    {
        return None;
    }
    let world = if plan.top.is_none()
        && start_floor.x == start.x
        && start_floor.z == start.z
        && finish_floor.x == finish.x
        && finish_floor.z == finish.z
    {
        original_world
    } else {
        Geometry::read_snapshot(snapshot, &[start_floor, finish_floor], agent, SEARCH_RADIUS)
    };
    if !validate_endpoint(&world, &plan.start, start_floor, ground)
        || !validate_endpoint(&world, &plan.finish, finish_floor, ground)
    {
        if !agent.can_jump || plan.start.projected || plan.finish.projected {
            return None;
        }
        return super::jump::wall_route_snapshot(
            snapshot,
            start_floor,
            finish_floor,
            ground,
            agent,
            &world,
        );
    }
    let anchor_start = Vec3::new(plan.start.anchor.x, ground, plan.start.anchor.y);
    let anchor_finish = Vec3::new(plan.finish.anchor.x, ground, plan.finish.anchor.y);
    if !anchor_start.is_finite() || !anchor_finish.is_finite() {
        return None;
    }
    if plan.start.projected && !validate_anchor(&world, anchor_start, ground) {
        return None;
    }
    if plan.finish.projected && !validate_anchor(&world, anchor_finish, ground) {
        return None;
    }
    let base = walking_route(plain, anchor_start, anchor_finish, agent, tallest, cache)
        .or_else(|| flat_route(&world, anchor_start, anchor_finish, agent));
    let candidate =
        super::jump::find_route(snapshot, anchor_start, anchor_finish, ground, agent, &world);
    let selected = match (base, candidate) {
        (Some(base), Some(jump)) => {
            if jump.cost + jump_toll(&jump, agent) + 1e-4 < base.cost {
                jump
            } else {
                base
            }
        }
        (Some(base), None) => base,
        (None, Some(jump)) => jump,
        (None, None) => return None,
    };
    attach_endpoints(&world, selected, &plan, start_floor, finish_floor)
}

fn jump_toll(route: &Route, agent: &Agent) -> f32 {
    let extra = agent.rate(JUMP) - 1.0;
    route
        .points
        .windows(2)
        .zip(route.actions.iter().skip(1))
        .filter(|(_, action)| **action == Action::Jump)
        .map(|(pair, _)| pair[0].distance(pair[1]) * extra)
        .sum()
}

fn walking_route(
    snapshot: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
    tallest: f32,
    cache: &MeshCache,
) -> Option<Route> {
    if !agent.can_jump || !agent.costs.is_empty() {
        return None;
    }
    let walker = Agent {
        can_jump: false,
        ..agent.clone()
    };
    match mesh::find_route(snapshot, (start, None), finish, &walker, tallest, cache) {
        mesh::Outcome::Found(route) => Some(route),
        mesh::Outcome::Blocked | mesh::Outcome::Unsupported => None,
    }
}

#[cfg(test)]
pub(super) fn find_path(
    dom: &Dom,
    _physics: &mut Physics,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
) -> Option<Route> {
    let snapshot = NavSnapshot::capture(dom);
    find_path_snapshot(
        &snapshot,
        start,
        finish,
        agent,
        agent.height,
        &MeshCache::default(),
        &[],
    )
}

fn validate_endpoint(
    world: &Geometry,
    endpoint: &endpoints::Endpoint,
    point: Vec3,
    ground: f32,
) -> bool {
    if endpoint.projected {
        supported_floor(world, point, ground)
    } else {
        world.clear(point, point)
    }
}

fn validate_anchor(world: &Geometry, point: Vec3, ground: f32) -> bool {
    world.clear(point, point) && supported_floor(world, point, ground)
}

fn supported_floor(world: &Geometry, point: Vec3, ground: f32) -> bool {
    world
        .support(point)
        .is_some_and(|support| (support.top - ground).abs() <= COORD_EPSILON)
}

fn attach_endpoints(
    world: &Geometry,
    route: Route,
    plan: &endpoints::Plan,
    start_floor: Vec3,
    finish_floor: Vec3,
) -> Option<Route> {
    if !plan.start.projected && !plan.finish.projected {
        return Some(route);
    }
    let first = *route.points.first()?;
    let last = *route.points.last()?;
    let mut points = Vec::with_capacity(route.points.len() + 2);
    let mut supports = Vec::with_capacity(route.supports.len() + 2);
    let mut actions = Vec::with_capacity(route.actions.len() + 2);
    let mut cost = route.cost;
    if plan.start.projected {
        let support = world.support(start_floor)?;
        if first.x == start_floor.x && first.z == start_floor.z {
            return None;
        }
        let segment = start_floor.distance(first);
        if !segment.is_finite() {
            return None;
        }
        cost += segment;
        points.push(start_floor);
        supports.push(Some(support));
        actions.push(Action::Walk);
    }
    points.extend(route.points);
    supports.extend(route.supports);
    actions.extend(route.actions);
    if plan.finish.projected {
        let support = world.support(finish_floor)?;
        if last.x == finish_floor.x && last.z == finish_floor.z {
            return None;
        }
        let segment = finish_floor.distance(last);
        if !segment.is_finite() {
            return None;
        }
        cost += segment;
        points.push(finish_floor);
        supports.push(Some(support));
        actions.push(Action::Walk);
    }
    if !cost.is_finite() {
        return None;
    }
    Some(Route {
        points,
        supports,
        actions,
        cost,
    })
}

fn flat_route(
    world: &Geometry,
    start_floor: Vec3,
    finish_floor: Vec3,
    agent: &Agent,
) -> Option<Route> {
    if !world.weighted() && world.clear(start_floor, finish_floor) {
        let points = space(&[start_floor, finish_floor], agent.waypoint_spacing)?;
        let cost = path_length(&points);
        return Some(route(world, points, cost));
    }
    let grid = Grid::new(start_floor, finish_floor);
    let (cells, mut cost) = grid.astar(world)?;
    let mut points = vec![start_floor];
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
    points.push(finish_floor);
    if world.weighted() {
        let (mut pulled, saved) = pull_plain_runs(world, &points);
        cost -= saved + turn_at_refused_corners(world, &mut pulled);
        points = pulled;
    }
    if !points.windows(2).all(|pair| world.clear(pair[0], pair[1])) {
        return None;
    }
    let points = space(&points, agent.waypoint_spacing)?;
    Some(route(world, points, cost))
}

fn pull_plain_runs(world: &Geometry, points: &[Vec3]) -> (Vec<Vec3>, f32) {
    let mut kept = vec![points[0]];
    let (mut from, mut saved) = (0, 0.0);
    while from + 1 < points.len() {
        let run = points[from..]
            .windows(2)
            .take_while(|pair| world.plain(pair[0], pair[1]))
            .count();
        let to = (from + 2..=from + run)
            .rev()
            .find(|&to| {
                world.plain(points[from], points[to]) && world.clear(points[from], points[to])
            })
            .unwrap_or(from + 1);
        saved += path_length(&points[from..=to]) - points[from].distance(points[to]);
        kept.push(points[to]);
        from = to;
    }
    (kept, saved)
}

fn turn_at_refused_corners(world: &Geometry, points: &mut [Vec3]) -> f32 {
    let mut saved = 0.0;
    for i in 1..points.len().saturating_sub(1) {
        let (from, turn, to) = (points[i - 1], points[i], points[i + 1]);
        if !world.plain(from, turn) || !world.plain(turn, to) {
            continue;
        }
        let through = |at: Vec3| from.distance(at) + at.distance(to);
        let better = world
            .refused_corners()
            .iter()
            .map(|corner| Vec3::new(corner.x, turn.y, corner.y))
            .filter(|&at| through(at) < through(turn) - TAUT_GAIN)
            .filter(|&at| within(at.xz(), from.xz(), turn.xz(), to.xz()))
            .filter(|&at| world.clear(from, at) && world.clear(at, to))
            .filter(|&at| world.plain(from, at) && world.plain(at, to))
            .min_by(|&a, &b| through(a).total_cmp(&through(b)));
        if let Some(at) = better {
            saved += through(turn) - through(at);
            points[i] = at;
        }
    }
    saved
}

fn within(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let turning = (b - a).perp_dot(c - a).signum();
    [(a, b), (b, c), (c, a)].into_iter().all(|(from, to)| {
        let edge = to - from;
        turning * edge.perp_dot(p - from) >= -TRIANGLE_SLACK * edge.length()
    })
}

pub(super) fn path_length(points: &[Vec3]) -> f32 {
    points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum()
}

fn route(world: &Geometry, points: Vec<Vec3>, cost: f32) -> Route {
    let supports = points.iter().map(|&p| world.support(p)).collect();
    let actions = vec![Action::Walk; points.len()];
    Route {
        points,
        supports,
        actions,
        cost,
    }
}

pub(super) fn space(points: &[Vec3], spacing: f32) -> Option<Vec<Vec3>> {
    let mut out = vec![points[0]];
    for pair in points.windows(2) {
        let (mut at, to) = (pair[0], pair[1]);
        if at == to {
            continue;
        }
        loop {
            let left = at.distance(to);
            if left <= spacing + SPACING_SLACK {
                break;
            }
            if out.len() >= MAX_WAYPOINTS {
                return None;
            }
            at += (to - at) * (spacing / left);
            out.push(at);
        }
        out.push(to);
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

    fn astar(&self, world: &Geometry) -> Option<(Vec<usize>, f32)> {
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
                return Some((path, entry.g));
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
