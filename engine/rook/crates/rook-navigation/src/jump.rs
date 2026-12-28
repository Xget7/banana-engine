use glam::{Vec2, Vec3, Vec3Swizzles};
use rook_dom::InstanceId;
use rook_types::PartShape;

use super::geometry::{
    Geometry, NavSnapshot, REGION_ABOVE_MARGIN, STEP, SnapshotPart, Support, TILE,
};
use super::search::{Route, space};
use super::{Action, Agent};

const PARTS_MARGIN: f32 = 64.0;
const STEP_LIMIT: f32 = 2.0;
const JUMP_LIMIT: f32 = 6.0;
const FLOOR_GAP_LIMIT: f32 = 6.5;
const GAP_EPSILON: f32 = 0.02;
const GRID_GAP_LIMIT: f64 = 6.0;
const OVERHEAD_CLEARANCE: f32 = 7.75;
const LOWER_LANE_REACH: f32 = 9.0;
const HOP_LIMIT: f32 = 4.0;
const JUMP_WEIGHT: f32 = 1.75;
const MOUNT_DRIFT: f32 = 1.0;
const AXIS_ALIGNED_EPS: f32 = 1e-5;
const MAX_WAYPOINTS: usize = 20_000;
const MAX_LINKS: usize = 20_000;
const EPS: f32 = 1e-4;

#[derive(Clone, Copy)]
struct Footprint {
    axis: Vec2,
    center: Vec2,
    half: Vec2,
}

impl Footprint {
    fn of(part: &SnapshotPart) -> Option<Self> {
        let cf = part.cframe();
        if !part.is_part()
            || part.shape() != PartShape::Block
            || cf.rotation.y_axis.xz().length_squared() > 1e-12
        {
            return None;
        }
        let axis = cf.rotation.x_axis.xz();
        if axis.length_squared() <= 1e-12 {
            return None;
        }
        let axis = axis.normalize();
        let size = part.raw_size()?;
        let center = project(axis, Vec2::new(cf.position.x, cf.position.z));
        let half = Vec2::new(size.x * 0.5, size.z * 0.5);
        if !center.is_finite() || !half.is_finite() || half.x <= 0.0 || half.y <= 0.0 {
            return None;
        }
        Some(Self { axis, center, half })
    }

    fn original_bounds(self) -> (Vec2, Vec2) {
        (self.center - self.half, self.center + self.half)
    }

    fn inset_bounds(self, radius: f32) -> (Vec2, Vec2) {
        let pad = radius * self.axis.abs().element_sum();
        (
            self.center - self.half + Vec2::splat(pad),
            self.center + self.half - Vec2::splat(pad),
        )
    }

    fn contains(self, p: Vec2) -> bool {
        let q = project(self.axis, p);
        let (lo, hi) = self.original_bounds();
        q.x >= lo.x - EPS && q.x <= hi.x + EPS && q.y >= lo.y - EPS && q.y <= hi.y + EPS
    }

    fn axis_aligned(self) -> bool {
        self.axis.x.abs() <= AXIS_ALIGNED_EPS || self.axis.y.abs() <= AXIS_ALIGNED_EPS
    }

    fn interval(self, a: Vec2, b: Vec2, lo: Vec2, hi: Vec2) -> Option<(f32, f32)> {
        line_interval(a, b, lo, hi)
    }
}

fn project(axis: Vec2, p: Vec2) -> Vec2 {
    Vec2::new(axis.dot(p), axis.perp_dot(p))
}

fn line_interval(a: Vec2, b: Vec2, lo: Vec2, hi: Vec2) -> Option<(f32, f32)> {
    let mut enter = 0.0f32;
    let mut exit = 1.0f32;
    for axis in 0..2 {
        let p = a[axis];
        let d = b[axis] - p;
        if d.abs() <= 1e-7 {
            if p < lo[axis] - EPS || p > hi[axis] + EPS {
                return None;
            }
        } else {
            let t0 = (lo[axis] - p) / d;
            let t1 = (hi[axis] - p) / d;
            enter = enter.max(t0.min(t1));
            exit = exit.min(t0.max(t1));
        }
    }
    if enter < exit - 1e-6 {
        Some((enter, exit))
    } else {
        None
    }
}

fn segment_hits_rect(a: Vec2, b: Vec2, lo: Vec2, hi: Vec2) -> bool {
    let mut enter = 0.0f32;
    let mut exit = 1.0f32;
    for axis in 0..2 {
        let d = b[axis] - a[axis];
        if d == 0.0 {
            if a[axis] <= lo[axis] || a[axis] >= hi[axis] {
                return false;
            }
        } else {
            let t0 = (lo[axis] - a[axis]) / d;
            let t1 = (hi[axis] - a[axis]) / d;
            enter = enter.max(t0.min(t1));
            exit = exit.min(t0.max(t1));
        }
    }
    enter < exit
}

struct PartInfo {
    id: InstanceId,
    lo: Vec3,
    hi: Vec3,
    material: &'static str,
    rate: f32,
    footprint: Option<Footprint>,
}

struct Block {
    part: InstanceId,
    footprint: Footprint,
    lo: Vec3,
    hi: Vec3,
    top: f32,
    material: &'static str,
    top_world: Geometry,
    low: bool,
}

fn collect_parts(
    snapshot: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
) -> Vec<PartInfo> {
    let reach = agent.radius + PARTS_MARGIN;
    let min_xz = start.xz().min(finish.xz()) - Vec2::splat(reach);
    let max_xz = start.xz().max(finish.xz()) + Vec2::splat(reach);
    let min = Vec3::new(min_xz.x, ground - 1.0, min_xz.y);
    let max = Vec3::new(
        max_xz.x,
        ground + agent.height + REGION_ABOVE_MARGIN,
        max_xz.y,
    );
    let size = max - min;
    let center = min + size * 0.5;
    if !size.is_finite() || !center.is_finite() || size.min_element() <= 0.0 {
        return Vec::new();
    }
    let parts = snapshot.parts_in_bounds(center - size * 0.5, center + size * 0.5, 0);
    let mut out = Vec::new();
    for part in parts {
        let Some((lo, hi)) = part.boxed() else {
            continue;
        };
        out.push(PartInfo {
            id: part.id,
            lo,
            hi,
            material: part.material,
            rate: snapshot.part_rate(part.id, agent),
            footprint: Footprint::of(part),
        });
    }
    out
}

fn collect_block(
    snapshot: &NavSnapshot,
    parts: &[PartInfo],
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
) -> Option<Block> {
    let line_a = start.xz();
    let line_b = finish.xz();
    let mut found: Option<Block> = None;
    for info in parts {
        let Some(footprint) = info.footprint else {
            continue;
        };
        let height = info.hi.y - ground;
        if height <= STEP + EPS || height > JUMP_LIMIT + EPS {
            continue;
        }
        if info.lo.y >= ground + agent.height - EPS {
            continue;
        }
        let (lo, hi) = footprint.original_bounds();
        let Some((enter, exit)) = footprint.interval(line_a, line_b, lo, hi) else {
            continue;
        };
        if enter <= EPS || exit >= 1.0 - EPS {
            continue;
        }
        if found.is_some() {
            return None;
        }
        let corners = [
            Vec3::new(info.lo.x, info.hi.y, info.lo.z),
            Vec3::new(info.lo.x, info.hi.y, info.hi.z),
            Vec3::new(info.hi.x, info.hi.y, info.lo.z),
            Vec3::new(info.hi.x, info.hi.y, info.hi.z),
        ];
        let top_world = Geometry::read_snapshot(snapshot, &corners, agent, 0.0);
        found = Some(Block {
            part: info.id,
            footprint,
            lo: info.lo,
            hi: info.hi,
            top: info.hi.y,
            material: info.material,
            top_world,
            low: height < STEP_LIMIT - EPS,
        });
    }
    found
}

struct Prepared {
    lane_start: Vec2,
    lane_finish: Vec2,
    cost: f32,
}

fn lane_point(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    a + (b - a) * t
}

fn ground_cost(world: &Geometry, a: Vec2, b: Vec2, ground: f32) -> f32 {
    let length = a.distance(b);
    if length <= EPS {
        return 0.0;
    }
    if !world.weighted() {
        return length;
    }
    let steps = ((length / 0.5).ceil() as usize).clamp(1, 64) as f32;
    let mut total = 0.0;
    for i in 0..steps as usize {
        let t = (i as f32 + 0.5) / steps;
        let p = lane_point(a, b, t);
        let point = Vec3::new(p.x, ground, p.y);
        total += length / steps * world.cost(point);
    }
    total
}

#[expect(clippy::too_many_arguments)]
fn prepare(
    block: &Block,
    parts: &[PartInfo],
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
    world: &Geometry,
    offset: f32,
) -> Option<Prepared> {
    let start2 = start.xz();
    let finish2 = finish.xz();
    let delta = finish2 - start2;
    let distance = delta.length();
    if distance <= EPS {
        return None;
    }
    let direction = delta / distance;
    let perp = Vec2::new(-direction.y, direction.x);
    let lane_start = start2 + perp * offset;
    let lane_finish = finish2 + perp * offset;
    let (top_lo, top_hi) = block.footprint.inset_bounds(agent.radius);
    if top_lo.x > top_hi.x || top_lo.y > top_hi.y {
        return None;
    }
    let (enter_top, exit_top) =
        block
            .footprint
            .interval(lane_start, lane_finish, top_lo, top_hi)?;
    let lane_length = lane_start.distance(lane_finish);
    if (exit_top - enter_top) * lane_length <= 1e-3 {
        return None;
    }
    let top_mid = lane_point(lane_start, lane_finish, (enter_top + exit_top) * 0.5);
    let top_entry = lane_point(lane_start, lane_finish, enter_top);
    let top_exit = lane_point(lane_start, lane_finish, exit_top);
    let shrink = (exit_top - enter_top) * 1e-4;
    let top_a = Vec3::new(
        lane_point(lane_start, lane_finish, enter_top + shrink).x,
        block.top,
        lane_point(lane_start, lane_finish, enter_top + shrink).y,
    );
    let top_b = Vec3::new(
        lane_point(lane_start, lane_finish, exit_top - shrink).x,
        block.top,
        lane_point(lane_start, lane_finish, exit_top - shrink).y,
    );
    if !block.top_world.clear(top_a, top_b) {
        return None;
    }
    let expanded_lo = Vec2::new(block.lo.x - agent.radius, block.lo.z - agent.radius);
    let expanded_hi = Vec2::new(block.hi.x + agent.radius, block.hi.z + agent.radius);
    let (wall_enter, wall_exit) =
        block
            .footprint
            .interval(lane_start, lane_finish, expanded_lo, expanded_hi)?;
    if wall_enter <= EPS || wall_exit >= 1.0 - EPS {
        return None;
    }
    let t0 = (wall_enter - 1e-3).max(0.0);
    let t1 = (wall_exit + 1e-3).min(1.0);
    let takeoff = lane_point(lane_start, lane_finish, t0);
    let landing = lane_point(lane_start, lane_finish, t1);
    let start_floor = Vec3::new(start2.x, ground, start2.y);
    let finish_floor = Vec3::new(finish2.x, ground, finish2.y);
    let lane_start_floor = Vec3::new(lane_start.x, ground, lane_start.y);
    let lane_finish_floor = Vec3::new(lane_finish.x, ground, lane_finish.y);
    let takeoff_floor = Vec3::new(takeoff.x, ground, takeoff.y);
    let landing_floor = Vec3::new(landing.x, ground, landing.y);
    if offset.abs() > EPS
        && (!world.clear(start_floor, lane_start_floor)
            || !world.clear(lane_finish_floor, finish_floor))
    {
        return None;
    }
    if !world.clear(lane_start_floor, takeoff_floor)
        || !world.clear(landing_floor, lane_finish_floor)
    {
        return None;
    }
    for part in parts {
        if part.id == block.part {
            continue;
        }
        if part.hi.y <= ground + STEP || part.lo.y >= block.top + agent.height - EPS {
            continue;
        }
        if segment_hits_rect(
            takeoff,
            landing,
            Vec2::new(part.lo.x - agent.radius, part.lo.z - agent.radius),
            Vec2::new(part.hi.x + agent.radius, part.hi.z + agent.radius),
        ) {
            return None;
        }
    }
    let top_cost = if block.top_world.weighted() {
        block
            .top_world
            .cost(Vec3::new(top_mid.x, block.top, top_mid.y))
    } else {
        1.0
    };
    if !top_cost.is_finite() {
        return None;
    }
    let gap_cost = |a: Vec2, b: Vec2| {
        let length = a.distance(b);
        if !world.weighted() {
            length
        } else {
            let mid = (a + b) * 0.5;
            length * world.cost(Vec3::new(mid.x, ground, mid.y))
        }
    };
    let mut cost = 0.0;
    if offset.abs() > EPS {
        cost += ground_cost(world, start2, lane_start, ground);
        cost += ground_cost(world, lane_finish, finish2, ground);
    }
    cost += ground_cost(world, lane_start, takeoff, ground);
    cost += gap_cost(takeoff, top_entry) + gap_cost(top_exit, landing);
    cost += (exit_top - enter_top) * lane_length * top_cost;
    cost += ground_cost(world, landing, lane_finish, ground);
    if !cost.is_finite() {
        return None;
    }
    Some(Prepared {
        lane_start,
        lane_finish,
        cost,
    })
}

#[expect(clippy::too_many_arguments)]
fn build_route(
    block: &Block,
    parts: &[PartInfo],
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
    world: &Geometry,
    offset: f32,
) -> Option<Route> {
    let prepared = prepare(block, parts, start, finish, ground, agent, world, offset)?;
    let jump = Action::Jump;
    if block.low {
        let points = space(&[start, finish], agent.waypoint_spacing)?;
        let supports = points
            .iter()
            .map(|&p| world.support(Vec3::new(p.x, ground, p.z)))
            .collect();
        let actions = vec![Action::Walk; points.len()];
        return Some(Route {
            points,
            supports,
            actions,
            cost: prepared.cost,
        });
    }
    let lane_start = Vec3::new(prepared.lane_start.x, ground, prepared.lane_start.y);
    let lane_finish = Vec3::new(prepared.lane_finish.x, ground, prepared.lane_finish.y);
    let raw = vec![start, lane_start, lane_finish, finish];
    let mut spaced = space(&raw, agent.waypoint_spacing)?;
    if !spaced
        .iter()
        .any(|p| block.footprint.contains(Vec2::new(p.x, p.z)))
    {
        let (lo, hi) = block.footprint.original_bounds();
        if let Some((enter, exit)) =
            block
                .footprint
                .interval(prepared.lane_start, prepared.lane_finish, lo, hi)
        {
            let mid = lane_point(
                prepared.lane_start,
                prepared.lane_finish,
                (enter + exit) * 0.5,
            );
            let finish_index = spaced
                .iter()
                .position(|p| Vec2::new(p.x, p.z).distance(prepared.lane_finish) <= EPS)
                .unwrap_or(spaced.len());
            let index = finish_index.clamp(1, spaced.len());
            spaced.insert(index, Vec3::new(mid.x, ground, mid.y));
        }
    }
    let mut points = Vec::with_capacity(spaced.len());
    let mut supports = Vec::with_capacity(spaced.len());
    let mut actions = Vec::with_capacity(spaced.len());
    let mut previous_top = false;
    for (i, position) in spaced.iter().enumerate() {
        let flat = Vec2::new(position.x, position.z);
        let on_top = block.footprint.contains(flat);
        if on_top {
            points.push(Vec3::new(position.x, block.top, position.z));
            supports.push(Some(Support {
                top: block.top,
                material: block.material,
                shaped: None,
            }));
        } else {
            let point = Vec3::new(position.x, ground, position.z);
            supports.push(world.support(point));
            points.push(point);
        }
        let action = if i == 0 {
            Action::Walk
        } else if on_top != previous_top {
            jump
        } else {
            Action::Walk
        };
        actions.push(action);
        previous_top = on_top;
    }
    if offset.abs() <= EPS && actions.last() == Some(&jump) {
        points.push(finish);
        supports.push(world.support(finish));
        actions.push(Action::Walk);
    }
    Some(Route {
        points,
        supports,
        actions,
        cost: prepared.cost,
    })
}

fn supported_surface(world: &Geometry, point: Vec3, ground: f32) -> bool {
    world
        .support(point)
        .is_some_and(|support| (support.top - ground).abs() <= EPS)
}

fn supported_ground(world: &Geometry, point: Vec3, ground: f32) -> bool {
    world.clear(point, point) && supported_surface(world, point, ground)
}

fn support_boundary(
    world: &Geometry,
    ground: f32,
    start: Vec3,
    finish: Vec3,
    a: f32,
    b: f32,
    supported: fn(&Geometry, Vec3, f32) -> bool,
) -> Option<f32> {
    let a_supported = supported(world, start.lerp_monotonic(finish, a), ground);
    let b_supported = supported(world, start.lerp_monotonic(finish, b), ground);
    if a_supported == b_supported {
        return None;
    }
    let (mut supported_t, mut unsupported_t) = if a_supported { (a, b) } else { (b, a) };
    for _ in 0..24 {
        let middle = (supported_t + unsupported_t) * 0.5;
        if supported(world, start.lerp_monotonic(finish, middle), ground) {
            supported_t = middle;
        } else {
            unsupported_t = middle;
        }
    }
    Some(supported_t)
}

fn gap_boundaries(
    world: &Geometry,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    supported: fn(&Geometry, Vec3, f32) -> bool,
) -> Option<(f32, f32)> {
    let length = start.distance(finish);
    if !length.is_finite() || length <= EPS {
        return None;
    }
    let steps = ((length / 0.25).ceil() as usize).max(1);
    let mut gap_start = None;
    let mut gap_end = None;
    let mut previous_supported = true;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let is_supported = supported(world, start.lerp_monotonic(finish, t), ground);
        if previous_supported && !is_supported {
            if gap_start.is_some() {
                return None;
            }
            gap_start = Some((i - 1, i));
        } else if !previous_supported && is_supported {
            if gap_end.is_some() {
                return None;
            }
            gap_end = Some((i - 1, i));
        } else if !is_supported && gap_end.is_some() {
            return None;
        }
        previous_supported = is_supported;
    }
    let (start_a, start_b) = gap_start?;
    let (end_a, end_b) = gap_end?;
    let takeoff_t = support_boundary(
        world,
        ground,
        start,
        finish,
        start_a as f32 / steps as f32,
        start_b as f32 / steps as f32,
        supported,
    )?;
    let landing_t = support_boundary(
        world,
        ground,
        start,
        finish,
        end_a as f32 / steps as f32,
        end_b as f32 / steps as f32,
        supported,
    )?;
    Some((takeoff_t, landing_t))
}

fn supporting_face(
    parts: &[PartInfo],
    ground: f32,
    point: Vec2,
    axis: usize,
    high: bool,
) -> Option<f32> {
    let mut face: Option<f32> = None;
    for info in parts {
        if (info.hi.y - ground).abs() > EPS {
            continue;
        }
        let Some(footprint) = info.footprint else {
            continue;
        };
        if !footprint.axis_aligned() {
            continue;
        }
        let lo = Vec2::new(info.lo.x, info.lo.z);
        let hi = Vec2::new(info.hi.x, info.hi.z);
        if point.x < lo.x - EPS
            || point.x > hi.x + EPS
            || point.y < lo.y - EPS
            || point.y > hi.y + EPS
        {
            continue;
        }
        let bound = if high { hi[axis] } else { lo[axis] };
        face = Some(match face {
            None => bound,
            Some(current) if high => current.max(bound),
            Some(current) => current.min(bound),
        });
    }
    face
}

fn exact_gap_interval(
    parts: &[PartInfo],
    ground: f32,
    takeoff: Vec3,
    landing: Vec3,
) -> Option<(f32, f32)> {
    let delta = landing.xz() - takeoff.xz();
    if !delta.is_finite() {
        return None;
    }
    let (axis, forward) = if delta.y.abs() <= EPS && delta.x.abs() > EPS {
        (0, delta.x > 0.0)
    } else if delta.x.abs() <= EPS && delta.y.abs() > EPS {
        (1, delta.y > 0.0)
    } else {
        return None;
    };
    let near = supporting_face(parts, ground, takeoff.xz(), axis, forward)?;
    let far = supporting_face(parts, ground, landing.xz(), axis, !forward)?;
    Some((near.min(far), near.max(far)))
}

fn grid_gap_fits(a: f32, b: f32) -> bool {
    if !a.is_finite() || !b.is_finite() {
        return false;
    }
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    (hi.floor() as f64 - lo.ceil() as f64) <= GRID_GAP_LIMIT
}

fn floor_gap_axis(start: Vec3, finish: Vec3) -> Option<(usize, bool)> {
    let delta = finish.xz() - start.xz();
    if delta.y.abs() <= EPS && delta.x.abs() > EPS {
        Some((0, delta.x > 0.0))
    } else if delta.x.abs() <= EPS && delta.y.abs() > EPS {
        Some((1, delta.y > 0.0))
    } else {
        None
    }
}

fn floor_gap_lane_at(
    start: Vec3,
    finish: Vec3,
    takeoff: Vec3,
    landing: Vec3,
    lane: f32,
) -> Option<(Vec3, Vec3)> {
    if !lane.is_finite() {
        return None;
    }
    let start2 = start.xz();
    let (axis, forward) = floor_gap_axis(start, finish)?;
    let lateral = 1 - axis;
    let boundary = takeoff.xz()[axis];
    let snapped = if forward {
        (boundary - 2.0 * EPS).ceil() - 1.0
    } else {
        (boundary + 2.0 * EPS).floor() + 1.0
    };
    if !snapped.is_finite() {
        return None;
    }
    if forward {
        if snapped > boundary + EPS || snapped < start2[axis] - EPS {
            return None;
        }
    } else if snapped < boundary - EPS || snapped > start2[axis] + EPS {
        return None;
    }
    let mut lane_takeoff = takeoff.xz();
    lane_takeoff[axis] = snapped;
    lane_takeoff[lateral] = lane;
    let mut lane_landing = landing.xz();
    lane_landing[lateral] = lane;
    if forward {
        if lane_landing[axis] <= lane_takeoff[axis] + EPS {
            return None;
        }
    } else if lane_landing[axis] >= lane_takeoff[axis] - EPS {
        return None;
    }
    Some((
        Vec3::new(lane_takeoff.x, takeoff.y, lane_takeoff.y),
        Vec3::new(lane_landing.x, landing.y, lane_landing.y),
    ))
}

fn floor_gap_lane(start: Vec3, finish: Vec3, takeoff: Vec3, landing: Vec3) -> Option<(Vec3, Vec3)> {
    let (axis, _) = floor_gap_axis(start, finish)?;
    let lateral = 1 - axis;
    let value = start.xz()[lateral];
    let lane = if lateral == 0 && value.rem_euclid(TILE) != 0.0 {
        value.floor() + 0.5
    } else {
        value.ceil() - 0.5
    };
    floor_gap_lane_at(start, finish, takeoff, landing, lane)
}

fn floor_gap_marker_axis(
    start: Vec3,
    finish: Vec3,
    edge: (f32, f32),
) -> Option<(usize, bool, f32)> {
    let (axis, forward) = floor_gap_axis(start, finish)?;
    let destination = if forward { edge.1 } else { edge.0 };
    if !destination.is_finite() {
        return None;
    }
    let snapped = if forward {
        destination.floor() + 1.0
    } else {
        destination.ceil() - 1.0
    };
    snapped.is_finite().then_some((axis, forward, snapped))
}

fn floor_gap_marker(
    start: Vec3,
    finish: Vec3,
    edge: (f32, f32),
    landing: Vec3,
    raw: &Geometry,
    ground: f32,
) -> Option<Vec3> {
    let (axis, forward, snapped) = floor_gap_marker_axis(start, finish, edge)?;
    let destination = if forward { edge.1 } else { edge.0 };
    let mut marker = landing.xz();
    marker[axis] = snapped;
    let finish_axis = finish.xz()[axis];
    if forward {
        if marker[axis] <= destination + EPS || marker[axis] >= finish_axis - EPS {
            return None;
        }
    } else if marker[axis] >= destination - EPS || marker[axis] <= finish_axis + EPS {
        return None;
    }
    let point = Vec3::new(marker.x, ground, marker.y);
    if !supported_ground(raw, point, ground) {
        return None;
    }
    if point.distance(Vec3::new(landing.x, ground, landing.z)) <= EPS {
        return None;
    }
    Some(point)
}

fn grid_lane_below(value: f32) -> Option<f32> {
    if !value.is_finite() {
        return None;
    }
    let lane = value.floor() - 0.5;
    lane.is_finite().then_some(lane)
}

fn grid_lane_above(value: f32) -> Option<f32> {
    if !value.is_finite() {
        return None;
    }
    let lane = value.ceil() + 0.5;
    lane.is_finite().then_some(lane)
}

fn high_overhead(part: &PartInfo, ground: f32, agent: &Agent) -> bool {
    part.lo.y >= ground + agent.height + OVERHEAD_CLEARANCE
}

fn part_covers_point(part: &PartInfo, point: Vec2) -> bool {
    match part.footprint {
        Some(footprint) => footprint.contains(point),
        None => {
            let lo = Vec2::new(part.lo.x, part.lo.z);
            let hi = Vec2::new(part.hi.x, part.hi.z);
            point.x >= lo.x - EPS
                && point.x <= hi.x + EPS
                && point.y >= lo.y - EPS
                && point.y <= hi.y + EPS
        }
    }
}

fn floor_gap_route(
    snapshot: &NavSnapshot,
    parts: &[PartInfo],
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
    world: &Geometry,
) -> Option<Route> {
    if !agent.can_jump || !start.is_finite() || !finish.is_finite() {
        return None;
    }
    if !supported_ground(world, start, ground) || !supported_ground(world, finish, ground) {
        return None;
    }
    let (takeoff_t, landing_t) = gap_boundaries(world, start, finish, ground, supported_ground)?;
    let raw_agent = Agent {
        radius: 0.0,
        radius_explicit: agent.radius_explicit,
        height: agent.height,
        can_jump: agent.can_jump,
        waypoint_spacing: agent.waypoint_spacing,
        costs: agent.costs.clone(),
    };
    let raw = Geometry::read_snapshot(
        snapshot,
        &[
            Vec3::new(start.x, ground, start.z),
            Vec3::new(finish.x, ground, finish.z),
        ],
        &raw_agent,
        PARTS_MARGIN,
    );
    if !supported_surface(&raw, start, ground) || !supported_surface(&raw, finish, ground) {
        return None;
    }
    let (raw_takeoff_t, raw_landing_t) =
        gap_boundaries(&raw, start, finish, ground, supported_surface)?;
    let raw_takeoff = start.lerp_monotonic(finish, raw_takeoff_t);
    let raw_landing = start.lerp_monotonic(finish, raw_landing_t);
    let gap = raw_takeoff.distance(raw_landing);
    if !gap.is_finite() || gap <= EPS {
        return None;
    }
    let exact = exact_gap_interval(parts, ground, raw_takeoff, raw_landing);
    let fits = match exact {
        Some((lo, hi)) => grid_gap_fits(lo, hi),
        None => gap <= FLOOR_GAP_LIMIT + GAP_EPSILON,
    };
    if !fits {
        return None;
    }
    let takeoff = Vec3::new(
        start.lerp_monotonic(finish, takeoff_t).x,
        ground,
        start.lerp_monotonic(finish, takeoff_t).z,
    );
    let landing = Vec3::new(
        start.lerp_monotonic(finish, landing_t).x,
        ground,
        start.lerp_monotonic(finish, landing_t).z,
    );
    let jump = Action::Jump;
    let negative_travel = matches!(floor_gap_axis(start, finish), Some((_, false)));
    let build = |takeoff: Vec3, landing: Vec3| -> Option<Route> {
        if !world.clear(start, takeoff) || !world.clear(landing, finish) {
            return None;
        }
        let marker =
            exact.and_then(|edge| floor_gap_marker(start, finish, edge, landing, &raw, ground));
        let jump_end = marker.unwrap_or(landing);
        for part in parts {
            if part.hi.y <= ground + STEP {
                continue;
            }
            let lo = Vec2::new(part.lo.x, part.lo.z);
            let hi = Vec2::new(part.hi.x, part.hi.z);
            if part.lo.y >= ground + agent.height - EPS {
                if high_overhead(part, ground, agent) {
                    if negative_travel && part_covers_point(part, takeoff.xz()) {
                        return None;
                    }
                    continue;
                }
                if segment_hits_rect(takeoff.xz(), jump_end.xz(), lo, hi) {
                    return None;
                }
                continue;
            }
            let lo = lo - Vec2::splat(agent.radius);
            let hi = hi + Vec2::splat(agent.radius);
            if segment_hits_rect(takeoff.xz(), landing.xz(), lo, hi) {
                return None;
            }
        }
        let landing_support = world.support(landing)?;
        if (landing_support.top - ground).abs() > EPS {
            return None;
        }
        let assemble = |start_point: Vec3, marker: Option<Vec3>| -> Option<Route> {
            let first = space(&[start, takeoff], agent.waypoint_spacing)?;
            let second = space(&[start_point, finish], agent.waypoint_spacing)?;
            let landing_index = first.len();
            let mut points = first;
            points.extend(second);
            let mut supports = Vec::with_capacity(points.len());
            for (i, &point) in points.iter().enumerate() {
                if marker.is_some() && i == landing_index {
                    let support = raw.support(point)?;
                    if (support.top - ground).abs() > EPS {
                        return None;
                    }
                    supports.push(Some(support));
                    continue;
                }
                let support = world.support(point)?;
                if (support.top - ground).abs() > EPS {
                    return None;
                }
                supports.push(Some(support));
            }
            let mut actions = vec![Action::Walk; points.len()];
            if landing_index >= points.len() {
                return None;
            }
            actions[landing_index] = jump;
            let cost: f32 =
                start.distance(takeoff) + takeoff.distance(landing) + landing.distance(finish);
            if !cost.is_finite() {
                return None;
            }
            Some(Route {
                points,
                supports,
                actions,
                cost,
            })
        };
        if let Some(marker) = marker
            && let Some(route) = assemble(marker, Some(marker))
        {
            return Some(route);
        }
        assemble(landing, None)
    };
    let default_lane = exact.and_then(|_| floor_gap_lane(start, finish, takeoff, landing));
    let base = build(takeoff, landing);
    if base.is_some()
        && let Some((lane_takeoff, lane_landing)) = default_lane
        && let Some(route) = build(lane_takeoff, lane_landing)
    {
        return Some(route);
    }
    if exact.is_some()
        && let Some((axis, _, marker_axis)) =
            exact.and_then(|edge| floor_gap_marker_axis(start, finish, edge))
    {
        let lateral = 1 - axis;
        let jump_start_axis = default_lane
            .map(|(lane_takeoff, _)| lane_takeoff.xz()[axis])
            .unwrap_or(takeoff.xz()[axis]);
        let span_lo = jump_start_axis.min(marker_axis);
        let span_hi = jump_start_axis.max(marker_axis);
        let mut lanes = Vec::new();
        for part in parts {
            if part.hi.y <= ground + STEP || part.lo.y < ground + agent.height - EPS {
                continue;
            }
            if high_overhead(part, ground, agent) && !negative_travel {
                continue;
            }
            let lo = Vec2::new(part.lo.x, part.lo.z);
            let hi = Vec2::new(part.hi.x, part.hi.z);
            if hi[axis] < span_lo - EPS || lo[axis] > span_hi + EPS {
                continue;
            }
            if let Some(lane) = grid_lane_below(lo[lateral]) {
                lanes.push(lane);
            }
            if let Some(lane) = grid_lane_above(hi[lateral]) {
                lanes.push(lane);
            }
        }
        let default_lateral = default_lane.map(|(takeoff, _)| takeoff.xz()[lateral]);
        let near_lower = |lane: f32| {
            default_lateral
                .is_some_and(|base| lane < base - EPS && base - lane <= LOWER_LANE_REACH + EPS)
        };
        let mut best: Option<(f32, f32, Route)> = None;
        for lane in lanes {
            let Some((lane_takeoff, lane_landing)) =
                floor_gap_lane_at(start, finish, takeoff, landing, lane)
            else {
                continue;
            };
            let Some(route) = build(lane_takeoff, lane_landing) else {
                continue;
            };
            let better = match &best {
                None => true,
                Some((best_lane, best_cost, _)) => match (near_lower(lane), near_lower(*best_lane))
                {
                    (true, false) => true,
                    (false, true) => false,
                    _ => {
                        route.cost + EPS < *best_cost
                            || ((route.cost - *best_cost).abs() <= EPS && lane < *best_lane)
                    }
                },
            };
            if better {
                best = Some((lane, route.cost, route));
            }
        }
        if let Some((_, _, route)) = best {
            return Some(route);
        }
    }
    base
}

#[derive(Clone, Copy)]
struct Travel {
    axis: usize,
    forward: bool,
}

impl Travel {
    fn new(start: Vec2, finish: Vec2, axis: usize) -> Option<Self> {
        let distance = finish[axis] - start[axis];
        (distance.abs() > EPS).then_some(Self {
            axis,
            forward: distance > 0.0,
        })
    }

    fn sign(self) -> f32 {
        if self.forward { 1.0 } else { -1.0 }
    }

    fn point(self, along: f32, lane: f32, ground: f32) -> Vec3 {
        if self.axis == 0 {
            Vec3::new(along, ground, lane)
        } else {
            Vec3::new(lane, ground, along)
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Wall {
    lo: f32,
    hi: f32,
}

impl Wall {
    fn of(part: &PartInfo, axis: usize) -> Self {
        Self {
            lo: part.lo.xz()[axis].floor(),
            hi: part.hi.xz()[axis].ceil(),
        }
    }

    fn takeoff(self, travel: Travel, radius: f32) -> f32 {
        if travel.forward {
            self.lo - radius - 1.0
        } else {
            self.hi + radius + 1.0
        }
    }

    fn landing(self, travel: Travel) -> f32 {
        if travel.forward {
            self.hi + 1.0
        } else {
            self.lo - 1.0
        }
    }

    fn beyond(self, travel: Travel, radius: f32) -> f32 {
        if travel.forward {
            self.hi + radius + 1.0
        } else {
            self.lo - radius - 1.0
        }
    }

    fn top(self, travel: Travel) -> (f32, f32) {
        if travel.forward {
            (self.lo + 1.0, self.hi - 1.0)
        } else {
            (self.hi - 1.0, self.lo + 1.0)
        }
    }

    fn cleared(self, travel: Travel, radius: f32) -> f32 {
        let reach = radius.max(1.0) + EPS;
        if travel.forward {
            self.hi + reach
        } else {
            self.lo - reach
        }
    }

    fn between(self, travel: Travel, start: f32, finish: f32) -> bool {
        let (enter, exit) = if travel.forward {
            (self.lo, self.hi)
        } else {
            (self.hi, self.lo)
        };
        (enter - start) * travel.sign() >= -EPS && (finish - exit) * travel.sign() >= -EPS
    }

    fn before(self, next: Self, travel: Travel) -> bool {
        if travel.forward {
            self.hi <= next.lo
        } else {
            self.lo >= next.hi
        }
    }

    fn hopped(self) -> bool {
        self.hi - self.lo <= HOP_LIMIT
    }
}

#[derive(Clone, Copy)]
struct Lane {
    at: f32,
    top: Support,
    rate: f32,
}

struct Crossing<'a> {
    parts: &'a [PartInfo],
    ground: f32,
    agent: &'a Agent,
    travel: Travel,
    wall: Wall,
}

impl Crossing<'_> {
    fn lane(&self, cell: i32) -> Option<Lane> {
        let axis = self.travel.axis;
        let ends = [
            self.wall.takeoff(self.travel, self.agent.radius),
            self.wall.beyond(self.travel, self.agent.radius),
        ];
        let (lo, hi) = (ends[0].min(ends[1]) + 1.0, ends[0].max(ends[1]) - 1.0);
        let mut stack: Vec<&PartInfo> = Vec::new();
        for part in self.parts {
            let along = Wall::of(part, axis);
            let across = Wall::of(part, 1 - axis);
            if part.hi.y - self.ground <= STEP
                || along.hi <= lo
                || along.lo >= hi
                || across.hi <= cell as f32
                || across.lo >= (cell + 1) as f32
                || high_overhead(part, self.ground, self.agent)
            {
                continue;
            }
            if !part.footprint.is_some_and(Footprint::axis_aligned) {
                return None;
            }
            stack.push(part);
        }
        stack.sort_by(|a, b| a.lo.y.total_cmp(&b.lo.y));
        let first = stack.first()?;
        let mut wall = Wall::of(first, axis);
        let raised = first.lo.y > self.ground + STEP_LIMIT;
        if raised && self.wall.hopped() {
            return None;
        }
        let mut top = Support {
            top: self.ground.max(first.lo.y),
            material: first.material,
            shaped: None,
        };
        let mut rate = first.rate;
        for part in stack {
            if part.lo.y > top.top + STEP {
                return None;
            }
            let along = Wall::of(part, axis);
            wall = Wall {
                lo: wall.lo.min(along.lo),
                hi: wall.hi.max(along.hi),
            };
            if part.hi.y > top.top {
                top = Support {
                    top: part.hi.y,
                    material: part.material,
                    shaped: None,
                };
                rate = part.rate;
            }
        }
        (wall == self.wall && top.top - self.ground <= JUMP_LIMIT + EPS).then_some(Lane {
            at: cell as f32 + 0.5,
            top,
            rate,
        })
    }

    fn stands(&self, cell: i32) -> bool {
        let middle = (self.wall.lo + self.wall.hi) * 0.5;
        self.parts.iter().any(|part| {
            let along = Wall::of(part, self.travel.axis);
            let across = Wall::of(part, 1 - self.travel.axis);
            part.hi.y > self.ground + STEP
                && part.lo.y <= self.ground + STEP
                && along.lo < middle
                && along.hi > middle
                && across.lo <= cell as f32
                && across.hi >= (cell + 1) as f32
        })
    }

    fn span(&self) -> Option<(i32, i32)> {
        let spans = self
            .parts
            .iter()
            .filter(|part| Wall::of(part, self.travel.axis) == self.wall)
            .map(|part| Wall::of(part, 1 - self.travel.axis));
        spans
            .reduce(|a, b| Wall {
                lo: a.lo.min(b.lo),
                hi: a.hi.max(b.hi),
            })
            .map(|span| (span.lo as i32, span.hi as i32))
    }

    fn lanes(&self, span: (i32, i32)) -> Vec<Lane> {
        (span.0..span.1)
            .filter_map(|cell| self.lane(cell))
            .collect()
    }

    fn known(&self, span: (i32, i32), from: f32, to: f32) -> (i32, i32) {
        (
            span.0.max((from.min(to) - PARTS_MARGIN).floor() as i32),
            span.1.min((from.max(to) + PARTS_MARGIN).ceil() as i32),
        )
    }

    fn leaps(&self, known: (i32, i32), world: &Geometry) -> Vec<Leap> {
        let &Self {
            ground,
            agent,
            travel,
            wall,
            ..
        } = self;
        let near = wall.takeoff(travel, agent.radius);
        let far = if wall.hopped() {
            wall.landing(travel)
        } else {
            wall.beyond(travel, agent.radius)
        };
        let lanes: Vec<Lane> = self
            .lanes(known)
            .into_iter()
            .filter(|lane| {
                [near, (wall.lo + wall.hi) * 0.5, far].iter().all(|&along| {
                    supported_surface(world, travel.point(along, lane.at, ground), ground)
                })
            })
            .collect();
        let mut leaps = Vec::new();
        for (i, lane) in lanes.iter().enumerate() {
            for exit in &lanes[i.saturating_sub(1)..(i + 2).min(lanes.len())] {
                let split = exit.at != lane.at;
                if (split && (wall.hopped() || (exit.at - lane.at).abs() > MOUNT_DRIFT))
                    || exit.top.top != lane.top.top
                {
                    continue;
                }
                let (jumped, top) = if wall.hopped() {
                    ((far - near).abs(), None)
                } else {
                    let (on, off) = wall.top(travel);
                    let points = [
                        travel.point(on, lane.at, lane.top.top),
                        travel.point(off, exit.at, lane.top.top),
                    ];
                    ((on - near).abs() + (far - off).abs(), Some((points, lane)))
                };
                leaps.push(Leap {
                    lanes: [lane.at, exit.at],
                    ground: [
                        travel.point(near, lane.at, ground),
                        travel.point(far, exit.at, ground),
                    ],
                    cleared: travel.point(wall.cleared(travel, agent.radius), exit.at, ground),
                    top: top.map(|(points, lane)| (points, lane.top)),
                    walked: top.map_or(0.0, |(points, lane)| {
                        points[0].distance(points[1]) * lane.rate
                    }),
                    jumped,
                });
            }
        }
        leaps
    }

    fn aims(&self, span: (i32, i32), start: f32, standable: impl Fn(i32) -> bool) -> Vec<f32> {
        let door = start.floor() as i32;
        let beside = |cell: &i32| self.stands(*cell);
        if door < span.0 || door >= span.1 || beside(&door) {
            return Vec::new();
        }
        let (Some(below), Some(above)) = (
            (span.0..door).rev().find(beside),
            (door + 1..span.1).find(beside),
        ) else {
            return Vec::new();
        };
        let tile = TILE as i32;
        let run = |cell: &i32| self.stands(*cell) && standable(*cell);
        let floor = below.div_euclid(tile) * tile;
        let ceiling = (above.div_euclid(tile) + 1) * tile;
        let low = (floor..=below).rev().take_while(run).last();
        let high = (above..ceiling).take_while(run).last();
        let toward = |near: i32, far: i32| (start + (near + far) as f32 * 0.5) * 0.5;
        low.map(|low| toward(low, below + 1))
            .into_iter()
            .chain(high.map(|high| toward(above, high + 1)))
            .collect()
    }
}

#[derive(Clone, Copy)]
struct Leap {
    lanes: [f32; 2],
    ground: [Vec3; 2],
    cleared: Vec3,
    top: Option<([Vec3; 2], Support)>,
    walked: f32,
    jumped: f32,
}

struct Crossed {
    leaps: Vec<Leap>,
    order: [f32; 5],
}

impl Crossed {
    fn before(&self, other: &Self) -> bool {
        for (a, b) in self.order.iter().zip(other.order) {
            if (a - b).abs() > EPS {
                return *a < b;
            }
        }
        false
    }

    fn route(self, start: Vec3, finish: Vec3, agent: &Agent, world: &Geometry) -> Option<Route> {
        let mut points = space(
            &[start, self.leaps.first()?.ground[0]],
            agent.waypoint_spacing,
        )?;
        let mut supports: Vec<_> = points.iter().map(|&point| world.support(point)).collect();
        let mut jumps = Vec::new();
        for (i, leap) in self.leaps.iter().enumerate() {
            jumps.push(points.len());
            if let Some(([on, off], support)) = leap.top {
                let over = space(&[on, off], agent.waypoint_spacing)?;
                supports.extend(over.iter().map(|_| Some(support)));
                points.extend(over);
                jumps.push(points.len());
            }
            let next = self.leaps.get(i + 1).map_or(finish, |leap| leap.ground[0]);
            let walk = space(&[leap.ground[1], next], agent.waypoint_spacing)?;
            supports.extend(walk.iter().map(|&point| world.support(point)));
            points.extend(walk);
            if points.len() > MAX_WAYPOINTS {
                return None;
            }
        }
        let mut actions = vec![Action::Walk; points.len()];
        for jump in jumps {
            actions[jump] = Action::Jump;
        }
        Some(Route {
            points,
            supports,
            actions,
            cost: self.order[2],
        })
    }
}

pub(super) fn wall_route_snapshot(
    snapshot: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
    world: &Geometry,
) -> Option<Route> {
    let parts = collect_parts(snapshot, start, finish, ground, agent);
    wall_route(&parts, start, finish, ground, agent, world)
}

fn wall_route(
    parts: &[PartInfo],
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
    world: &Geometry,
) -> Option<Route> {
    let mut best: Option<Crossed> = None;
    let mut rows: Vec<Vec<Crossing>> = Vec::new();
    for axis in 0..2 {
        let Some(travel) = Travel::new(start.xz(), finish.xz(), axis) else {
            continue;
        };
        let mut walls: Vec<Wall> = Vec::new();
        for part in parts {
            let wall = Wall::of(part, axis);
            let rise = part.hi.y - ground;
            if rise <= STEP_LIMIT - EPS
                || rise > JUMP_LIMIT + EPS
                || part.lo.y >= ground + agent.height - EPS
                || walls.contains(&wall)
            {
                continue;
            }
            if wall.between(travel, start.xz()[axis], finish.xz()[axis]) {
                walls.push(wall);
            }
        }
        let row: Vec<Crossing> = walls
            .into_iter()
            .map(|wall| Crossing {
                parts,
                ground,
                agent,
                travel,
                wall,
            })
            .collect();
        for crossing in &row {
            if let Some(found) = cross(crossing, start, finish, world)
                && best.as_ref().is_none_or(|best| found.before(best))
            {
                best = Some(found);
            }
        }
        rows.push(row);
    }
    if best.is_none() {
        for row in rows {
            if let Some(found) = cross_row(row, start, finish, world)
                && best.as_ref().is_none_or(|best| found.before(best))
            {
                best = Some(found);
            }
        }
    }
    best?.route(start, finish, agent, world)
}

fn cross(crossing: &Crossing, start: Vec3, finish: Vec3, world: &Geometry) -> Option<Crossed> {
    let &Crossing {
        ground,
        agent,
        travel,
        wall,
        ..
    } = crossing;
    let lateral = 1 - travel.axis;
    let span = crossing.span()?;
    let from = start.xz()[lateral];
    let near = wall.takeoff(travel, agent.radius);
    let supported = |lane: f32| supported_surface(world, travel.point(near, lane, ground), ground);
    let bounds = [wall.lo - agent.radius, wall.hi + agent.radius];
    let clears = |lane: f32| {
        let cleared = travel.point(wall.cleared(travel, agent.radius), lane, ground);
        world.clear_wall_approach(start, travel.point(near, lane, ground), travel.axis, bounds)
            && world.clear_wall_approach(finish, cleared, travel.axis, bounds)
    };
    let known = crossing.known(span, from, finish.xz()[lateral]);
    let aims = crossing.aims(known, from, |cell| supported(cell as f32 + 0.5));
    let open = |cell: i32| supported(cell as f32 + 0.5) && !crossing.stands(cell);
    let upward = if open(span.0 - 1) == open(span.1) {
        lateral == 0 && from.rem_euclid(TILE) != 0.0
    } else {
        open(span.1)
    };
    let leftward = if from.rem_euclid(TILE) == 0.0 {
        false
    } else {
        travel.forward == (lateral == 0)
    };
    let mut best: Option<Crossed> = None;
    for leap in crossing.leaps(known, world) {
        let [lane, exit] = leap.lanes;
        let walked = leap.walked
            + ground_cost(world, start.xz(), leap.ground[0].xz(), ground)
            + ground_cost(world, leap.ground[1].xz(), finish.xz(), ground);
        let detour = |aim: f32| [(aim - from).abs(), (lane - aim).abs()];
        let [reach, miss] = aims
            .iter()
            .map(|&aim| detour(aim))
            .min_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])))
            .unwrap_or_default();
        let up = if aims.is_empty() { upward } else { leftward };
        let found = Crossed {
            leaps: vec![leap],
            order: [
                reach,
                miss,
                walked + leap.jumped * JUMP_WEIGHT,
                (lane - from).abs(),
                if up { -lane } else { lane },
            ],
        };
        if walked.is_finite()
            && best.as_ref().is_none_or(|best| found.before(best))
            && clears(lane)
            && (exit == lane || clears(exit))
        {
            best = Some(found);
        }
    }
    best
}

fn cross_row(
    mut row: Vec<Crossing>,
    start: Vec3,
    finish: Vec3,
    world: &Geometry,
) -> Option<Crossed> {
    if row.len() < 2 {
        return None;
    }
    let &Crossing { ground, travel, .. } = row.first()?;
    let lateral = 1 - travel.axis;
    let (from, to) = (start.xz()[lateral], finish.xz()[lateral]);
    row.sort_by(|a, b| {
        let along = |crossing: &Crossing| crossing.wall.landing(travel) * travel.sign();
        along(a).total_cmp(&along(b))
    });
    let mut checks = MAX_LINKS;
    let mut clear = |a: Vec3, b: Vec3| {
        if checks == 0 {
            return false;
        }
        checks -= 1;
        world.clear(a, b)
    };
    let upward = lateral == 0 && from.rem_euclid(TILE) != 0.0;
    let mut reached: Vec<(Wall, Crossed)> = Vec::new();
    let mut best: Option<Crossed> = None;
    for crossing in &row {
        let Some(span) = crossing.span() else {
            continue;
        };
        let known = crossing.known(span, from, to);
        let mut landed = Vec::new();
        for leap in crossing.leaps(known, world) {
            let [lane, exit] = leap.lanes;
            let takeoff = leap.ground[0];
            let step = |at: Vec3, before: [f32; 5]| {
                let walked = ground_cost(world, at.xz(), takeoff.xz(), ground) + leap.walked;
                [
                    0.0,
                    0.0,
                    before[2] + walked + leap.jumped * JUMP_WEIGHT,
                    before[3] + (lane - at.xz()[lateral]).abs(),
                    before[4] + if upward { -lane } else { lane },
                ]
            };
            let mut entry: Option<Crossed> = None;
            let order = step(start, [0.0; 5]);
            if order[2].is_finite() && clear(start, takeoff) {
                entry = Some(Crossed {
                    leaps: vec![leap],
                    order,
                });
            }
            for (wall, earlier) in &reached {
                let Some(last) = earlier.leaps.last() else {
                    continue;
                };
                let found = Crossed {
                    leaps: Vec::new(),
                    order: step(last.ground[1], earlier.order),
                };
                if wall.before(crossing.wall, travel)
                    && found.order[2].is_finite()
                    && entry.as_ref().is_none_or(|entry| found.before(entry))
                    && clear(last.cleared, takeoff)
                {
                    let mut leaps = earlier.leaps.clone();
                    leaps.push(leap);
                    entry = Some(Crossed { leaps, ..found });
                }
            }
            let Some(entry) = entry else {
                continue;
            };
            let landing = leap.ground[1].xz();
            let mut order = entry.order;
            order[2] += ground_cost(world, landing, finish.xz(), ground);
            order[3] += (to - exit).abs();
            let found = Crossed {
                leaps: Vec::new(),
                order,
            };
            if order[2].is_finite()
                && best.as_ref().is_none_or(|best| found.before(best))
                && clear(leap.cleared, finish)
            {
                best = Some(Crossed {
                    leaps: entry.leaps.clone(),
                    order,
                });
            }
            landed.push((crossing.wall, entry));
        }
        reached.extend(landed);
    }
    best
}

pub(super) fn find_route(
    snapshot: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
    world: &Geometry,
) -> Option<Route> {
    if !start.is_finite() || !finish.is_finite() {
        return None;
    }
    let parts = collect_parts(snapshot, start, finish, ground, agent);
    let over_wall = |parts: &[PartInfo]| {
        agent
            .can_jump
            .then(|| wall_route(parts, start, finish, ground, agent, world))
            .flatten()
    };
    let Some(block) = collect_block(snapshot, &parts, start, finish, ground, agent) else {
        return floor_gap_route(snapshot, &parts, start, finish, ground, agent, world)
            .or_else(|| over_wall(&parts));
    };
    if !block.low && !agent.can_jump {
        return None;
    }
    if block.low {
        return build_route(&block, &parts, start, finish, ground, agent, world, 0.0);
    }
    if let Some(route) = over_wall(&parts) {
        return Some(route);
    }
    let span = (finish - start).abs();
    let cell = (span.x.max(span.z) / 512.0).max(1.0);
    let half = cell * 0.5;
    let offsets = [-half, half, 0.0];
    let mut best: Option<Route> = None;
    for offset in offsets {
        if offset == 0.0 && best.is_some() {
            continue;
        }
        let Some(route) = build_route(&block, &parts, start, finish, ground, agent, world, offset)
        else {
            continue;
        };
        if best
            .as_ref()
            .is_none_or(|current| route.cost + EPS < current.cost)
        {
            best = Some(route);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::grid_gap_fits;

    #[test]
    fn floor_gap_grid_planes_match_boundary_and_axes() {
        assert!(!grid_gap_fits(163.0, 170.0));
        assert!(grid_gap_fits(163.25, 170.5));
        assert!(!grid_gap_fits(163.75, 171.0));
        assert!(!grid_gap_fits(163.5, 171.0));
        assert!(grid_gap_fits(163.5, 170.5));
        assert!(grid_gap_fits(170.5, 163.25));
        assert!(!grid_gap_fits(171.0, 163.75));
        assert!(!grid_gap_fits(-170.0, -163.0));
        assert!(grid_gap_fits(-170.5, -163.25));
        assert!(!grid_gap_fits(-171.0, -163.75));
        assert!(!grid_gap_fits(f32::NAN, 1.0));
    }
}
