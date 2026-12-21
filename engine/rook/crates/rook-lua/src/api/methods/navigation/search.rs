//! Bounded A* in the horizontal plane at the starting height.

mod endpoints;
mod transition;

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use glam::Vec3;
use rook_dom::Dom;
use rook_physics::Physics;

use super::Agent;
use super::WALK;
use super::geometry::{Geometry, Support};

pub(super) struct Route {
    pub(super) points: Vec<Vec3>,
    pub(super) supports: Vec<Option<Support>>,
    pub(super) actions: Vec<u32>,
    pub(super) cost: f32,
}

// Creator Hub pathfinding guidance gives a 3,000 stud request limit
// and 20,000 search nodes. Also cap the output of tiny spacing requests.
const MAX_DISTANCE: f32 = 3000.0;
const MAX_NODES: usize = 20_000;
const MAX_WAYPOINTS: usize = 20_000;
const MAX_SIDE: usize = 512;
const SEARCH_RADIUS: f32 = 64.0;
const WORLD_BOUNDARY: f32 = 64.0;
const COORD_EPSILON: f32 = 1e-4;

pub(super) fn find_path(
    dom: &mut Dom,
    physics: &mut Physics,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
) -> Option<Route> {
    if !start.is_finite() || !finish.is_finite() || start.distance(finish) > MAX_DISTANCE {
        return None;
    }
    let original_start = start;
    let original_finish = finish;
    let (original_world, ground) =
        Geometry::read_supported(dom, physics, start, finish, agent, SEARCH_RADIUS)?;
    let plan = endpoints::plan(dom, physics, start, finish, ground, agent)?;
    if let Some(raised) = plan.raised {
        return transition::find_route(
            dom,
            physics,
            start,
            finish,
            ground,
            &original_world,
            &raised,
            agent,
        );
    }
    let ground = plan.top.unwrap_or(ground);
    let start_floor = Vec3::new(plan.start.point.x, ground, plan.start.point.y);
    let finish_floor = Vec3::new(plan.finish.point.x, ground, plan.finish.point.y);
    if !start_floor.is_finite()
        || !finish_floor.is_finite()
        || start_floor.distance(finish_floor) > MAX_DISTANCE
    {
        return None;
    }
    let world = if plan.top.is_none()
        && start_floor.x == original_start.x
        && start_floor.z == original_start.z
        && finish_floor.x == original_finish.x
        && finish_floor.z == original_finish.z
    {
        original_world
    } else {
        Geometry::read(
            dom,
            physics,
            &[start_floor, finish_floor],
            agent,
            SEARCH_RADIUS,
        )
    };
    if !validate_endpoint(&world, &plan.start, start_floor, ground)
        || !validate_endpoint(&world, &plan.finish, finish_floor, ground)
    {
        return None;
    }
    if plan.same_face {
        if !supported_segment(&world, start_floor, finish_floor, ground) {
            return None;
        }
        let points = vec![start_floor, finish_floor];
        let cost = start_floor.distance(finish_floor);
        return Some(route(&world, points, cost));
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
    if plan.start.projected != plan.finish.projected && !world.weighted() {
        let direction = finish_floor - start_floor;
        let offset = (anchor_start - start_floor) + (finish_floor - anchor_finish);
        if direction.cross(offset) == Vec3::ZERO
            && direction.dot(offset) > 0.0
            && direction.length_squared() > offset.length_squared()
            && world.clear(anchor_start, anchor_finish)
        {
            let points = space(&[start_floor, finish_floor], agent.waypoint_spacing)?;
            if points[1..points.len() - 1]
                .iter()
                .all(|&p| world.clear(p, p))
            {
                return Some(route(&world, points, direction.length()));
            }
        }
    }
    let portal_y = (original_start.y == original_finish.y).then_some(original_start.y);
    let base = flat_route(&world, anchor_start, anchor_finish, portal_y, agent);
    let candidate = super::jump::find_route(
        dom,
        physics,
        anchor_start,
        anchor_finish,
        ground,
        agent,
        &world,
    );
    let selected = match (base, candidate) {
        (Some(base), Some(jump)) => {
            if jump.cost + 1e-4 < base.cost {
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

fn supported_segment(world: &Geometry, start: Vec3, finish: Vec3, ground: f32) -> bool {
    let length = start.distance(finish);
    if !length.is_finite() || length <= COORD_EPSILON {
        return false;
    }
    let steps = ((length / 0.25).ceil() as usize).clamp(1, 12_000);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        if !supported_floor(world, start.lerp(finish, t), ground) {
            return false;
        }
    }
    true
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
        actions.push(WALK);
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
        actions.push(WALK);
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
    portal_y: Option<f32>,
    agent: &Agent,
) -> Option<Route> {
    if !world.weighted() && world.clear(start_floor, finish_floor) {
        let points = match portal(world, start_floor, finish_floor, portal_y, agent) {
            Some(portal) => vec![start_floor, portal, finish_floor],
            None => vec![start_floor, finish_floor],
        };
        let points = space(&points, agent.waypoint_spacing)?;
        let cost = path_length(&points);
        return Some(route(world, points, cost));
    }
    let grid = Grid::new(start_floor, finish_floor);
    let (cells, cost) = grid.astar(world)?;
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
    if !points.windows(2).all(|pair| world.clear(pair[0], pair[1])) {
        return None;
    }
    let points = space(&points, agent.waypoint_spacing)?;
    Some(route(world, points, cost))
}

pub(super) fn path_length(points: &[Vec3]) -> f32 {
    points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum()
}

fn portal(
    world: &Geometry,
    start: Vec3,
    finish: Vec3,
    query_y: Option<f32>,
    agent: &Agent,
) -> Option<Vec3> {
    if start.y != finish.y {
        return None;
    }
    let query_y = query_y?;
    let integral = query_y.fract().abs() <= COORD_EPSILON;
    let x_axis =
        (start.z - finish.z).abs() <= COORD_EPSILON && (start.x - finish.x).abs() > COORD_EPSILON;
    let z_axis = !x_axis
        && (start.x - finish.x).abs() <= COORD_EPSILON
        && (start.z - finish.z).abs() > COORD_EPSILON;
    if !x_axis && !z_axis {
        return None;
    }
    let (from, to, transverse) = if x_axis {
        (start.x, finish.x, start.z)
    } else {
        (start.z, finish.z, start.x)
    };
    if !on_boundary(transverse) {
        return None;
    }
    let forward = to > from;
    let bends = if x_axis {
        forward == integral
    } else {
        forward != integral
    };
    if !bends {
        return None;
    }
    let crossing = single_crossing(from, to)?;
    let inset = if agent.radius_explicit {
        agent.radius + 0.5
    } else {
        1.5
    };
    let offset = if integral { 1.0 } else { -1.0 } * inset;
    let shifted = transverse + offset;
    let point = if x_axis {
        Vec3::new(crossing, start.y, shifted)
    } else {
        Vec3::new(shifted, start.y, crossing)
    };
    if !world.clear(start, point) || !world.clear(point, finish) {
        return None;
    }
    Some(point)
}

fn on_boundary(value: f32) -> bool {
    (value - (value / WORLD_BOUNDARY).round() * WORLD_BOUNDARY).abs() <= COORD_EPSILON
}

fn single_crossing(a: f32, b: f32) -> Option<f32> {
    let (lo, hi) = if a < b { (a, b) } else { (b, a) };
    let mut k = (lo / WORLD_BOUNDARY).floor() + 1.0;
    let mut boundary = k * WORLD_BOUNDARY;
    if boundary <= lo + COORD_EPSILON {
        k += 1.0;
        boundary = k * WORLD_BOUNDARY;
    }
    if boundary >= hi - COORD_EPSILON || boundary + WORLD_BOUNDARY < hi - COORD_EPSILON {
        return None;
    }
    Some(boundary)
}

fn route(world: &Geometry, points: Vec<Vec3>, cost: f32) -> Route {
    let supports = points.iter().map(|&p| world.support(p)).collect();
    let actions = vec![WALK; points.len()];
    Route {
        points,
        supports,
        actions,
        cost,
    }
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

#[cfg(test)]
mod tests {
    use crate::Runtime;
    use crate::runtime::scheduler::{Clock, Queue};
    use rook_dom::Dom;

    const PRELUDE: &str = r#"
local service = game:GetService("PathfindingService")
local floorTop = 2000.25
local queryY = 2000.5
local function box(x, y, z, sx, sy, sz)
    local p = Instance.new("Part")
    p.Anchored = true
    p.Size = Vector3.new(sx, sy, sz)
    p.Position = Vector3.new(x, y, z)
    p.Parent = workspace
    return p
end
local function floor()
    return box(160, floorTop - 0.5, 160, 60, 1, 60)
end
local function blocker(x, z, width)
    return box(x, floorTop + 20, z, width, 40, width)
end
local function near(a, b)
    return math.abs(a - b) <= 0.002
end
local function assert_point(wp, x, y, z)
    local p = wp.Position
    assert(near(p.X, x) and near(p.Y, y) and near(p.Z, z), tostring(p))
end
local function assert_walk(points)
    for i, wp in ipairs(points) do
        assert(wp.Action == Enum.PathWaypointAction.Walk, i .. " action")
        assert(wp.Label == "Plastic", i .. " label")
    end
end
local function box_distance(p, x0, x1, z0, z1)
    local dx = math.max(x0 - p.X, 0, p.X - x1)
    local dz = math.max(z0 - p.Z, 0, p.Z - z1)
    return math.sqrt(dx * dx + dz * dz)
end
local function assert_interior_clearance(points, x0, x1, z0, z1, radius)
    for i = 2, #points - 1 do
        local d = box_distance(points[i].Position, x0, x1, z0, z1)
        assert(d >= radius - 0.002, i .. " clearance " .. tostring(d))
    end
end
local function route(path, a, b)
    path:ComputeAsync(a, b)
    assert(path.Status == Enum.PathStatus.Success, tostring(path.Status))
    return path:GetWaypoints()
end
local function no_path(path, a, b)
    path:ComputeAsync(a, b)
    assert(path.Status == Enum.PathStatus.NoPath, tostring(path.Status))
    assert(#path:GetWaypoints() == 0)
end
"#;

    fn step(rt: &Runtime) {
        let dt = rt.world_mut().scheduler.begin_frame();
        rt.render_step(dt);
        rt.restyle();
        rt.resume_due(Queue::Legacy);
        rt.step_run_service_animation(dt);
        rt.step_animations(dt);
        rt.step_run_service_simulation(dt);
        let rs = rt.world().dom.find_service("RunService");
        if let Some(rs) = rs {
            rt.fire_event(rs, "Heartbeat", dt);
            rt.drain_deferred();
        }
        rt.resume_due(Queue::Task);
    }

    fn run(script: &str, frames: u32) -> Vec<String> {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.run_source(
            "Workspace.Script",
            &format!("{PRELUDE}\n{script}\nprint('done')"),
            None,
        )
        .unwrap();
        for _ in 0..frames {
            step(&rt);
        }
        rt.take_log()
            .into_iter()
            .map(|e| match e.kind {
                crate::runtime::world::MessageType::Error => format!("ERR {}", e.message),
                _ => e.message,
            })
            .collect()
    }

    fn scene(script: &str, frames: u32) {
        let out = run(script, frames);
        assert_eq!(out, ["done"], "\nscript:\n{script}");
    }

    #[test]
    fn horizontal_exits_preserve_waypoint_spacing_for_tall_and_wide_blocks() {
        scene(
            r#"
        floor()
        local p = service:CreatePath({AgentRadius = 2})
        for _, width in ipairs({8, 16}) do
            local wall = box(160, floorTop + 4, 160, width, 8, width)
            local edge = 160 - width / 2
            local inside = Vector3.new(edge + 1, queryY, 160.5)
            local outside = Vector3.new(140, queryY, 160.5)
            for _, reverse in ipairs({false, true}) do
                local points = route(p, reverse and outside or inside, reverse and inside or outside)
                assert(#points == (edge - 140) / 4 + 1)
                assert_walk(points)
                for i, wp in ipairs(points) do
                    local dx = 4 * (i - 1)
                    assert_point(wp, reverse and 140 + dx or edge - dx, 2001, 160.5)
                end
            end
            wall:Destroy()
        end
    "#,
            160,
        );
    }

    #[test]
    fn blocked_endpoint_projects_to_nearest_raw_face_with_clearance() {
        scene(
            r#"
        floor()
        blocker(151, 160, 8)
        local a, b = Vector3.new(150, queryY, 160), Vector3.new(170, queryY, 160)
        local p = service:CreatePath({AgentRadius = 2})
        local points = route(p, a, b)
        assert_walk(points)
        assert_point(points[1], 147, 2001, 160)
        assert_point(points[#points], 170, 2001, 160)
        assert_interior_clearance(points, 147, 155, 156, 164, 2)
    "#,
            120,
        );
    }

    #[test]
    fn both_blocked_endpoints_project_and_detour_with_clearance() {
        scene(
            r#"
        floor()
        blocker(160, 160, 16)
        local a, b = Vector3.new(154, queryY, 161), Vector3.new(166, queryY, 159)
        local p = service:CreatePath({AgentRadius = 2})
        local points = route(p, a, b)
        assert_walk(points)
        assert_point(points[1], 152, 2001, 161)
        assert_point(points[#points], 168, 2001, 159)
        assert_interior_clearance(points, 152, 168, 152, 168, 2)
    "#,
            120,
        );
    }

    #[test]
    fn coincident_projected_endpoints_are_no_path() {
        scene(
            r#"
        floor()
        blocker(160, 160, 16)
        local a, b = Vector3.new(154, queryY, 161), Vector3.new(155, queryY, 161)
        local p = service:CreatePath({AgentRadius = 2})
        no_path(p, a, b)
    "#,
            120,
        );
    }

    #[test]
    fn same_face_projection_keeps_the_face_segment() {
        scene(
            r#"
        floor()
        blocker(160, 160, 16)
        local a, b = Vector3.new(154, queryY, 162), Vector3.new(154, queryY, 158)
        local p = service:CreatePath({AgentRadius = 2})
        local points = route(p, a, b)
        assert_walk(points)
        assert(#points == 2)
        assert_point(points[1], 152, 2001, 162)
        assert_point(points[2], 152, 2001, 158)
    "#,
            120,
        );
    }

    #[test]
    fn projected_endpoint_radius_matches_measured_zero_raw_offset() {
        scene(
            r#"
        floor()
        blocker(160, 160, 16)
        local a, b = Vector3.new(154, queryY, 161), Vector3.new(166, queryY, 159)
        for _, radius in ipairs({1, 2, 4}) do
            local p = service:CreatePath({AgentRadius = radius})
            local points = route(p, a, b)
            assert_walk(points)
            assert_point(points[1], 152, 2001, 161)
            assert_point(points[#points], 168, 2001, 159)
            assert_interior_clearance(points, 152, 168, 152, 168, radius)
        end
    "#,
            160,
        );
    }

    #[test]
    fn outside_endpoint_is_not_projected() {
        scene(
            r#"
        floor()
        blocker(151, 160, 8)
        local a, b = Vector3.new(140, queryY, 160), Vector3.new(170, queryY, 160)
        local p = service:CreatePath({AgentRadius = 2})
        local points = route(p, a, b)
        assert_walk(points)
        assert_point(points[1], 140, 2001, 160)
        assert_point(points[#points], 170, 2001, 160)
        assert_interior_clearance(points, 147, 155, 156, 164, 2)
    "#,
            120,
        );
    }

    #[test]
    fn tied_endpoint_projects_to_a_nearest_raw_face() {
        scene(
            r#"
        floor()
        blocker(160, 160, 16)
        local a, b = Vector3.new(160, queryY, 160), Vector3.new(180, queryY, 161)
        local p = service:CreatePath({AgentRadius = 2})
        local points = route(p, a, b)
        assert_walk(points)
        local first = points[1].Position
        local on_face = (near(first.X, 152) or near(first.X, 168)) and first.Z >= 152 and first.Z <= 168
            or (near(first.Z, 152) or near(first.Z, 168)) and first.X >= 152 and first.X <= 168
        assert(on_face and first.Y == 2001, tostring(first))
        assert_point(points[#points], 180, 2001, 161)
        assert_interior_clearance(points, 152, 168, 152, 168, 2)
    "#,
            120,
        );
    }

    #[test]
    fn raised_endpoint_traverses_supported_tops_with_asymmetric_height_limit() {
        scene(
            r#"
        floor()
        local p = service:CreatePath({AgentRadius = 2})
        local cases = {
            {8, 1, true}, {8, 2, true}, {8, 4, true}, {8, 6, true},
            {8, 7, false}, {16, 7, false}, {4, 6, true}, {4, 7, false},
            {4, 7.25, false}, {8, 7.25, false}, {8, 7.5, false},
            {8, 7.75, false}, {16, 7.25, false}, {16, 7.75, false},
        }
        local function has_jump(points)
            for _, wp in ipairs(points) do
                if wp.Action == Enum.PathWaypointAction.Jump then return true end
            end
            return false
        end
        local function check_route(points, top, low)
            if low then
                assert_walk(points)
                for _, wp in ipairs(points) do assert_point(wp, wp.Position.X, 2001, wp.Position.Z) end
            else
                assert(has_jump(points))
                for _, wp in ipairs(points) do
                    assert(wp.Label == "Jump" or wp.Label == "Plastic")
                end
                assert(points[1].Position.Y == 2001 or points[1].Position.Y == top)
                assert(points[#points].Position.Y == 2001 or points[#points].Position.Y == top)
            end
        end
        for _, item in ipairs(cases) do
            local width, height, ingress = item[1], item[2], item[3]
            local top = math.ceil(floorTop + height)
            local low = height < 2
            local wall = box(160, floorTop + height / 2, 160, width, height, width)
            local inside = Vector3.new(160 - width / 2 + 1, queryY, 160.5)
            local outside = Vector3.new(140, queryY, 160.5)
            local out = route(p, inside, outside)
            check_route(out, top, low)
            if low then
                assert_point(out[1], inside.X, 2001, 160.5)
            else
                assert_point(out[1], inside.X, top, 160.5)
                assert_point(out[#out], 140, 2001, 160.5)
            end
            if ingress then
                local back = route(p, outside, inside)
                check_route(back, top, low)
                if low then
                    assert_point(back[#back], inside.X, 2001, 160.5)
                else
                    assert_point(back[1], 140, 2001, 160.5)
                    assert_point(back[#back], inside.X, top, 160.5)
                end
            else
                no_path(p, outside, inside)
            end
            wall:Destroy()
        end
    "#,
            280,
        );
    }

    #[test]
    fn raised_endpoint_projection_follows_the_rounded_query_height() {
        scene(
            r#"
        floor()
        local p = service:CreatePath({AgentRadius = 2})
        local wall = box(160, floorTop + 4, 160, 8, 8, 8)
        local low = Vector3.new(157, queryY, 160.5)
        local out_low = Vector3.new(140, queryY, 160.5)
        local side = route(p, low, out_low)
        assert_walk(side)
        assert_point(side[1], 156, 2001, 160.5)
        local reverse_side = route(p, out_low, low)
        assert_walk(reverse_side)
        assert_point(reverse_side[#reverse_side], 156, 2001, 160.5)
        local high_y = floorTop + 2
        local high = Vector3.new(157, high_y, 160.5)
        local out_high = Vector3.new(140, high_y, 160.5)
        local top = route(p, high, out_high)
        assert_point(top[1], 157, 2009, 160.5)
        assert_point(top[#top], 140, 2001, 160.5)
        assert(top[1].Action == Enum.PathWaypointAction.Walk)
        local jumped = false
        for _, wp in ipairs(top) do
            if wp.Action == Enum.PathWaypointAction.Jump then jumped = true end
        end
        assert(jumped)
        no_path(p, out_high, high)
    "#,
            180,
        );
        scene(
            r#"
        local top = 2000
        box(160, top - 0.5, 160, 60, 1, 60)
        local p = service:CreatePath({AgentRadius = 2})
        local wall = box(160, top + 4, 160, 8, 8, 8)
        local inside = Vector3.new(157, top + 0.25, 160.5)
        local outside = Vector3.new(140, top + 0.25, 160.5)
        local points = route(p, inside, outside)
        assert_point(points[1], 157, 2008, 160.5)
        assert_point(points[#points], 140, 2000, 160.5)
        no_path(p, outside, inside)
        wall.Size = Vector3.new(8, 7.75, 8)
        wall.Position = Vector3.new(160, top + 3.875, 160)
        local lower = route(p, inside, outside)
        assert_point(lower[1], 157, 2008, 160.5)
        assert_point(lower[#lower], 140, 2000, 160.5)
        no_path(p, outside, inside)
    "#,
            180,
        );
    }

    #[test]
    fn raised_endpoint_respects_material_costs_and_blocked_landings() {
        scene(
            r#"
        floor()
        local wall = box(160, floorTop + 2, 160, 8, 4, 8)
        local inside = Vector3.new(157, queryY, 160.5)
        local outside = Vector3.new(140, queryY, 160.5)
        wall.Material = Enum.Material.Wood
        local closed = service:CreatePath({AgentRadius = 2, Costs = {Wood = math.huge}})
        no_path(closed, inside, outside)
        local pricey = service:CreatePath({AgentRadius = 2, Costs = {Wood = 100}})
        local points = route(pricey, inside, outside)
        assert_point(points[1], 157, 2005, 160.5)
        assert(points[1].Action == Enum.PathWaypointAction.Walk and points[1].Label == "Wood")
        assert_point(points[#points], 140, 2001, 160.5)
        wall.Material = Enum.Material.Plastic
        local strip = box(145, floorTop - 0.25, 160, 4, 0.5, 60)
        strip.Material = Enum.Material.Wood
        local cut = service:CreatePath({AgentRadius = 2, Costs = {Wood = math.huge}})
        no_path(cut, inside, outside)
        strip:Destroy()
    "#,
            180,
        );
        scene(
            r#"
        floor()
        local block = box(160, floorTop + 2, 160, 8, 4, 8)
        box(152, floorTop + 12, 160, 2, 24, 8)
        box(168, floorTop + 12, 160, 2, 24, 8)
        box(160, floorTop + 12, 152, 16, 24, 2)
        box(160, floorTop + 12, 168, 16, 24, 2)
        local inside = Vector3.new(157, queryY, 160.5)
        local outside = Vector3.new(140, queryY, 160.5)
        local p = service:CreatePath({AgentRadius = 2})
        no_path(p, inside, outside)
        block:Destroy()
    "#,
            180,
        );
    }

    #[test]
    fn projected_endpoint_routes_cross_floor_gaps_only_with_jump() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(155, floorTop + 20, 155, 12, 40, 8)
        box(155, floorTop + 20, 173, 12, 40, 8)
        box(160, floorTop - 0.5, 153, 60, 1, 20)
        local second = box(160, floorTop - 0.5, 173, 60, 1, 20)
        local a, b = Vector3.new(149.5, queryY, 153), Vector3.new(149.5, queryY, 175)
        for _, gap in ipairs({0, 2, 4, 8}) do
            second.CFrame = CFrame.new(160, floorTop - 0.5, 173 + gap)
            task.wait(0.4)
            for _, jump in ipairs({true, false}) do
                local p = service:CreatePath({AgentRadius = 2, AgentCanJump = jump})
                for _, reverse in ipairs({false, true}) do
                    local from, to = reverse and b or a, reverse and a or b
                    local id = gap .. "-" .. tostring(jump) .. "-" .. tostring(reverse)
                    if gap == 0 then
                        local points = route(p, from, to)
                        assert_point(points[1], 149, 2001, reverse and 175 or 153)
                        assert_point(points[#points], 149, 2001, reverse and 153 or 175)
                        for i, wp in ipairs(points) do
                            assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " " .. i)
                        end
                    elseif jump and gap <= 4 then
                        local points = route(p, from, to)
                        assert(#points >= 4, id .. " count")
                        assert_point(points[1], 149, 2001, reverse and 175 or 153)
                        assert_point(points[#points], 149, 2001, reverse and 153 or 175)
                        local jumps, landing = 0, nil
                        for i, wp in ipairs(points) do
                            if wp.Action == Enum.PathWaypointAction.Jump then
                                assert(wp.Label == "Jump", id .. " jump label")
                                jumps = jumps + 1
                                landing = i
                            else
                                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
                            end
                        end
                        assert(jumps == 1 and landing and landing > 1 and landing < #points, id .. " jumps " .. jumps)
                        for i = 2, #points - 1 do
                            local q = points[i].Position
                            local front = math.min(box_distance(q, 149, 161, 151, 159), box_distance(q, 149, 161, 169, 177))
                            assert(front >= 1.998, id .. " clearance " .. i .. " " .. tostring(front))
                        end
                    else
                        no_path(p, from, to)
                    end
                end
            end
        end
    "#,
            240,
        );
    }

    #[test]
    fn ambiguous_overlap_and_unsupported_blockers_are_denied() {
        scene(
            r#"
        floor()
        local first = blocker(151, 160, 8)
        local second = blocker(153, 160, 8)
        local p = service:CreatePath({AgentRadius = 2})
        local function check(fromX, fromZ, allowed)
            local from = Vector3.new(fromX, queryY, fromZ)
            local goal = Vector3.new(170, queryY, 160)
            for _, reverse in ipairs({false, true}) do
                p:ComputeAsync(reverse and goal or from, reverse and from or goal)
                assert(p.Status == Enum.PathStatus.Success, tostring(p.Status))
                local points = p:GetWaypoints()
                assert(#points >= 2, "count " .. #points)
                local projected = reverse and points[#points] or points[1]
                assert(near(projected.Position.X, 152) and near(projected.Position.Y, 2001), tostring(projected.Position))
                local on_face = false
                for _, z in ipairs(allowed) do
                    if near(projected.Position.Z, z) then on_face = true end
                end
                assert(on_face, tostring(projected.Position))
                local endpoint = reverse and points[1] or points[#points]
                assert_point(endpoint, 170, 2001, 160)
                for i, wp in ipairs(points) do
                    assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", i .. " action")
                    if i > 1 then
                        local d = (wp.Position - points[i - 1].Position).Magnitude
                        assert(d > 0 and d <= 4.002, i .. " spacing " .. d)
                    end
                end
                for i = 2, #points - 1 do
                    local d = box_distance(points[i].Position, 147, 157, 156, 164)
                    assert(d >= 1.998, i .. " clearance " .. tostring(d))
                end
            end
        end
        check(152, 160, {156, 164})
        check(152, 159, {156})
        check(152, 161, {164})
        second:Destroy()
        local rotated = blocker(151, 160, 8)
        rotated.CFrame = CFrame.new(150, floorTop + 20, 160) * CFrame.Angles(0, math.pi / 4, 0)
        local function rotated_projection_is_a_local_limitation(path, a, b)
            path:ComputeAsync(a, b)
            assert(path.Status == Enum.PathStatus.NoPath, "rotated blocker projection is a local limitation; Studio succeeds here")
            assert(#path:GetWaypoints() == 0)
        end
        local from = Vector3.new(150, queryY, 160)
        local goal = Vector3.new(170, queryY, 160)
        rotated_projection_is_a_local_limitation(p, from, goal)
        rotated_projection_is_a_local_limitation(p, goal, from)
        rotated:Destroy()
        first:Destroy()
    "#,
            160,
        );
    }
}
