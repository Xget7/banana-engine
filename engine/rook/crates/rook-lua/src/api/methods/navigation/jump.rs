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
    use crate::Runtime;
    use crate::runtime::scheduler::{Clock, Queue};
    use rook_dom::Dom;

    use super::grid_gap_fits;

    const PRELUDE: &str = r#"
local service = game:GetService("PathfindingService")
local function box(x, y, z, sx, sy, sz)
    local p = Instance.new("Part")
    p.Anchored = true
    p.Size = Vector3.new(sx, sy, sz)
    p.Position = Vector3.new(x, y, z)
    p.Parent = workspace
    return p
end
local function route(path, a, b)
    path:ComputeAsync(a, b)
    assert(path.Status == Enum.PathStatus.Success, "status " .. tostring(path.Status))
    return path:GetWaypoints()
end
local function no_path(path, a, b)
    path:ComputeAsync(a, b)
    assert(path.Status == Enum.PathStatus.NoPath, "status " .. tostring(path.Status))
    assert(#path:GetWaypoints() == 0)
end
local function assert_endpoints(points, a, b)
    assert(points[1].Position == a and points[#points].Position == b)
end
local function assert_actions(points, expected, label)
    assert(#points == #expected)
    for i, action in ipairs(expected) do
        local wanted = action == "J" and Enum.PathWaypointAction.Jump or Enum.PathWaypointAction.Walk
        assert(points[i].Action == wanted, i .. " action")
        if action == "J" then
            assert(points[i].Label == "Jump", i .. " label " .. tostring(points[i].Label))
        else
            assert(points[i].Label == (label or "Plastic"), i .. " label " .. tostring(points[i].Label))
        end
    end
end
local function assert_walk_only(points, label)
    for i, wp in ipairs(points) do
        assert(wp.Action == Enum.PathWaypointAction.Walk, i .. " action")
        assert(wp.Label == (label or "Plastic"), i .. " label " .. tostring(wp.Label))
    end
end
local function max_side(points, z)
    local out = 0
    for _, wp in ipairs(points) do
        out = math.max(out, math.abs(wp.Position.Z - z))
    end
    return out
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
    fn open_slabs_step_jump_and_detour_by_agent_can_jump() {
        scene(
            r#"
        local floor = box(160, 1999.75, 160, 60, 1, 60)
        local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
        local modes = {
            { opts = { AgentRadius = 2, AgentCanJump = true }, jump = true },
            { opts = { AgentRadius = 2 }, jump = true },
            { opts = { AgentRadius = 2, AgentCanJump = false }, jump = false },
        }
        for _, mode in ipairs(modes) do
            local p = service:CreatePath(mode.opts)
            local base = route(p, a, b)
            assert_endpoints(base, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
            assert_actions(base, { "W", "W", "W", "W", "W", "W" })
        end
        for _, height in ipairs({ 1, 2, 3, 4, 5 }) do
            local slab = box(160, 1999.75 + height, 160, 14, 1, 14)
            task.wait()
            for _, mode in ipairs(modes) do
                local p = service:CreatePath(mode.opts)
                local points = route(p, a, b)
                if height == 1 then
                    assert_actions(points, { "W", "W", "W", "W", "W", "W" })
                    assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
                elseif mode.jump then
                    assert_actions(points, { "W", "W", "J", "W", "W", "W", "J", "W" })
                    assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
                    local top = math.ceil(2000.25 + height)
                    for i = 3, 6 do
                        assert(points[i].Position.Y == top, i .. " top height")
                    end
                    assert(points[7].Position.Y == 2001)
                else
                    assert_walk_only(points)
                    assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
                    assert(#points > 8 and max_side(points, 160) >= 8.5)
                end
            end
            slab:Destroy()
            task.wait()
        end
    "#,
            800,
        );
    }

    #[test]
    fn channel_limits_step_jump_and_no_path_by_height() {
        scene(
            r#"
        box(160, 1999.75, 160, 60, 1, 60)
        box(160, 2006.25, 152.5, 60, 12, 1)
        box(160, 2006.25, 167.5, 60, 12, 1)
        local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
        for _, height in ipairs({ 1, 1.75, 2, 4, 5.25, 6, 7 }) do
            local block = box(160, 2000.25 + height / 2, 160, 14, height, 14)
            task.wait()
            for _, can in ipairs({ true, false }) do
                local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = can })
                if height < 2 then
                    local points = route(p, a, b)
                    assert_actions(points, { "W", "W", "W", "W", "W", "W" })
                    assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
                elseif height <= 6 and can then
                    local points = route(p, a, b)
                    assert_actions(points, { "W", "W", "J", "W", "W", "W", "J", "W" })
                    assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
                    local top = math.ceil(2000.25 + height)
                    for i = 3, 6 do
                        assert(points[i].Position.Y == top, i .. " top height")
                    end
                    assert(points[7].Position.Y == 2001)
                else
                    no_path(p, a, b)
                end
            end
            block:Destroy()
            task.wait()
        end
    "#,
            800,
        );
    }

    #[test]
    fn overhead_obstruction_blocks_jump_shortcut() {
        scene(
            r#"
        box(160, 1999.75, 160, 60, 1, 60)
        local block = box(160, 2000.25 + 1, 160, 14, 2, 14)
        local ceiling = box(160, 2008.25, 160, 14, 8, 14)
        local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
        for _, can in ipairs({ true, false }) do
            local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = can })
            local points = route(p, a, b)
            assert_walk_only(points)
            assert_endpoints(points, Vector3.new(150, 2001, 160), Vector3.new(170, 2001, 160))
            assert(max_side(points, 160) >= 8.5)
        end
        ceiling:Destroy()
        block:Destroy()
        task.wait()
        box(160, 2006.25, 152.5, 60, 12, 1)
        box(160, 2006.25, 167.5, 60, 12, 1)
        block = box(160, 2000.25 + 1, 160, 14, 2, 14)
        ceiling = box(160, 2008.25, 160, 14, 8, 14)
        for _, can in ipairs({ true, false }) do
            local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = can })
            no_path(p, a, b)
        end
    "#,
            600,
        );
    }

    #[test]
    fn a_narrow_top_is_crossed_in_one_jump() {
        scene(
            r#"
        box(160, 1999.75, 160, 60, 1, 60)
        box(160, 2006.25, 152.5, 60, 12, 1)
        box(160, 2006.25, 167.5, 60, 12, 1)
        box(160, 2000.25 + 1, 160, 2, 2, 14)
        local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
        local walker = service:CreatePath({ AgentRadius = 2, AgentCanJump = false })
        no_path(walker, a, b)
        local jumper = service:CreatePath({ AgentRadius = 2, AgentCanJump = true, WaypointSpacing = math.huge })
        local points = route(jumper, a, b)
        assert_actions(points, { "W", "W", "J", "W" })
        assert(points[2].Position.X == 156 and points[3].Position.X == 162)
    "#,
            600,
        );
    }

    #[test]
    fn costs_compare_jump_and_detour() {
        scene(
            r#"
        box(160, 1999.75, 160, 60, 1, 60)
        local block = box(160, 2000.25 + 1, 160, 14, 2, 14)
        block.Material = Enum.Material.Wood
        local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
        local expensive = service:CreatePath({ AgentRadius = 2, Costs = { Wood = 100 } })
        local high = route(expensive, a, b)
        assert_walk_only(high)
        assert(max_side(high, 160) >= 8.5)
        local blocked = service:CreatePath({ AgentRadius = 2, Costs = { Wood = math.huge } })
        local avoided = route(blocked, a, b)
        assert_walk_only(avoided)
        assert(max_side(avoided, 160) >= 8.5)
        local cheap = service:CreatePath({ AgentRadius = 2, Costs = { Wood = 0.5 } })
        local jumped = route(cheap, a, b)
        assert(#jumped == 8)
        assert(jumped[3].Action == Enum.PathWaypointAction.Jump and jumped[3].Label == "Jump")
        assert(jumped[7].Action == Enum.PathWaypointAction.Jump and jumped[7].Label == "Jump")
        assert(jumped[1].Label == "Plastic" and jumped[2].Label == "Plastic" and jumped[8].Label == "Plastic")
        for i = 4, 6 do
            assert(jumped[i].Action == Enum.PathWaypointAction.Walk and jumped[i].Label == "Wood")
        end
    "#,
            400,
        );
    }

    #[test]
    fn full_wall_rejects_all_jump_modes() {
        scene(
            r#"
        box(160, 1999.75, 160, 60, 1, 60)
        box(160, 2006.25, 160, 1, 12, 60)
        local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
        local modes = {
            { AgentRadius = 2, AgentCanJump = true },
            { AgentRadius = 2 },
            { AgentRadius = 2, AgentCanJump = false },
        }
        for _, opts in ipairs(modes) do
            local p = service:CreatePath(opts)
            no_path(p, a, b)
        end
    "#,
            200,
        );
    }

    #[test]
    fn projected_floor_gap_routes_stay_supported_across_reach_boundary() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(155, floorTop + 20, 155, 12, 40, 8)
        box(155, floorTop + 20, 173, 12, 40, 8)
        box(160, floorTop - 0.5, 153, 60, 1, 20)
        local third = box(160, floorTop - 0.5, 175, 60, 1, 20)
        local a, b = Vector3.new(149.5, queryY, 153), Vector3.new(149.5, queryY, 175)
        local function supported(point, gap)
            local x, z = point.X, point.Z
            if math.abs(x - 160) > 30.001 then
                return false
            end
            if gap == 0 then
                return z >= 143 - 0.001 and z <= 183 + 0.001
            end
            return (z >= 143 - 0.001 and z <= 163 + 0.001)
                or (z >= 163 + gap - 0.001 and z <= 183 + gap + 0.001)
        end
        local function surface(point, gap)
            local x, z = point.X, point.Z
            if math.abs(x - 160) > 30.001 then
                return false
            end
            if gap == 0 then
                return z >= 143 - 0.001 and z <= 183 + 0.001
            end
            return (z >= 143 - 0.001 and z <= 163 + 0.001)
                or (z >= 163 + gap - 0.001 and z <= 183 + gap + 0.001)
        end
        for _, gap in ipairs({0, 4.5, 5, 5.5, 6, 6.5, 7, 8}) do
            third.CFrame = CFrame.new(160, floorTop - 0.5, 173 + gap)
            task.wait(0.4)
            for _, jump in ipairs({true, false}) do
                local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = jump })
                for _, reverse in ipairs({false, true}) do
                    local from, to = reverse and b or a, reverse and a or b
                    local id = gap .. "-" .. tostring(jump) .. "-" .. tostring(reverse)
                    if gap == 0 or (jump and gap <= 6.5) then
                        local points = route(p, from, to)
                        assert_endpoints(points, Vector3.new(149, 2001, reverse and 175 or 153), Vector3.new(149, 2001, reverse and 153 or 175))
                        local jumps, landing = 0, nil
                        for i, wp in ipairs(points) do
                            if wp.Action == Enum.PathWaypointAction.Jump then
                                assert(wp.Label == "Jump", id .. " jump label")
                                assert(surface(wp.Position, gap), id .. " jump surface " .. i .. " " .. tostring(wp.Position))
                                local edge = reverse and 163 or 163 + gap
                                local marker = wp.Position.Z
                                if reverse then
                                    assert(marker <= edge + 0.001 and marker >= edge - 1.001, id .. " jump marker " .. marker)
                                else
                                    assert(marker >= edge - 0.001 and marker <= edge + 1.001, id .. " jump marker " .. marker)
                                end
                                jumps = jumps + 1
                                landing = i
                            else
                                assert(supported(wp.Position, gap), id .. " support " .. i .. " " .. tostring(wp.Position))
                                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
                            end
                        end
                        if gap == 0 then
                            assert(jumps == 0 and #points >= 2, id .. " walk " .. jumps)
                        else
                            assert(jumps == 1 and landing and landing > 1 and landing < #points, id .. " jumps " .. jumps)
                        end
                    else
                        no_path(p, from, to)
                    end
                end
            end
        end
    "#,
            800,
        );
    }

    #[test]
    fn floor_gap_controls_reject_full_obstruction_and_project_an_outside_goal() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(160, floorTop - 0.5, 153, 60, 1, 20)
        box(160, floorTop - 0.5, 177.5, 60, 1, 20)
        local a, b = Vector3.new(160, queryY, 153), Vector3.new(160, queryY, 175)
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        route(p, a, b)
        local wall = box(160, floorTop + 10, 165.75, 64, 20, 4)
        no_path(p, a, b)
        no_path(p, b, a)
        wall:Destroy()
        task.wait()
        local beyond = route(p, a, Vector3.new(160, queryY, 190))
        assert_endpoints(beyond, Vector3.new(160, 2001, 153), Vector3.new(160, 2001, 188))
        route(p, a, b)
        local roof = box(160, floorTop + 8, 165.75, 64, 10, 10)
        no_path(p, a, b)
        roof:Destroy()
        task.wait()
        route(p, a, b)
    "#,
            240,
        );
    }

    #[test]
    fn floor_gap_reach_requires_jump_and_valid_support_both_directions() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(55, floorTop + 20, 155, 12, 40, 8)
        box(55, floorTop + 20, 173, 12, 40, 8)
        box(160, floorTop - 0.5, 153, 60, 1, 20)
        local second = box(160, floorTop - 0.5, 173, 60, 1, 20)
        local a, b = Vector3.new(160, queryY, 153), Vector3.new(160, queryY, 175)
        local function supported(point, gap)
            local x, z = point.X, point.Z
            if math.abs(x - 160) > 28.001 then
                return false
            end
            if gap == 0 then
                return z >= 145 - 0.001 and z <= 181 + 0.001
            end
            return (z >= 145 - 0.001 and z <= 161 + 0.001)
                or (z >= 165 + gap - 0.001 and z <= 181 + gap + 0.001)
        end
        local function surface(point, gap)
            local x, z = point.X, point.Z
            if math.abs(x - 160) > 30.001 then
                return false
            end
            if gap == 0 then
                return z >= 143 - 0.001 and z <= 183 + 0.001
            end
            return (z >= 143 - 0.001 and z <= 163 + 0.001)
                or (z >= 163 + gap - 0.001 and z <= 183 + gap + 0.001)
        end
        for _, gap in ipairs({0, 2, 4, 4.5, 5, 5.5, 6, 6.5, 7, 7.5, 8}) do
            second.CFrame = CFrame.new(160, floorTop - 0.5, 173 + gap)
            task.wait(0.4)
            for _, jump in ipairs({true, false}) do
                local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = jump })
                for _, reverse in ipairs({false, true}) do
                    local from, to = reverse and b or a, reverse and a or b
                    local id = gap .. "-" .. tostring(jump) .. "-" .. tostring(reverse)
                    if gap == 0 or (jump and gap <= 6.5) then
                        local points = route(p, from, to)
                        assert_endpoints(points, Vector3.new(160, 2001, reverse and 175 or 153), Vector3.new(160, 2001, reverse and 153 or 175))
                        local jumps, landing = 0, nil
                        for i, wp in ipairs(points) do
                            if wp.Action == Enum.PathWaypointAction.Jump then
                                assert(wp.Label == "Jump", id .. " jump label")
                                assert(surface(wp.Position, gap), id .. " jump surface " .. i .. " " .. tostring(wp.Position))
                                local edge = reverse and 163 or 163 + gap
                                local marker = wp.Position.Z
                                if reverse then
                                    assert(marker <= edge + 0.001 and marker >= edge - 1.001, id .. " jump marker " .. marker)
                                else
                                    assert(marker >= edge - 0.001 and marker <= edge + 1.001, id .. " jump marker " .. marker)
                                end
                                jumps = jumps + 1
                                landing = i
                            else
                                assert(supported(wp.Position, gap), id .. " support " .. i .. " " .. tostring(wp.Position))
                                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
                            end
                        end
                        if gap == 0 then
                            assert(jumps == 0 and #points >= 2, id .. " walk " .. jumps)
                        else
                            assert(jumps == 1 and landing and landing > 1 and landing < #points, id .. " jumps " .. jumps)
                        end
                    else
                        no_path(p, from, to)
                    end
                end
            end
        end
    "#,
            800,
        );
    }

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

    #[test]
    fn floor_gap_grid_planes_match_phase_shift_boundaries() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local first = box(160, floorTop - 0.5, 153, 60, 1, 20)
        local second = box(160, floorTop - 0.5, 173, 60, 1, 20)
        local rows = {
            { off = 0, ok = { true, true, false, false } },
            { off = 0.25, ok = { true, true, true, true } },
            { off = 0.5, ok = { true, true, true, true } },
            { off = 0.75, ok = { true, true, true, false } },
            { off = 1, ok = { true, true, false, false } },
        }
        local gaps = { 6.5, 6.75, 7, 7.25 }
        for _, row in ipairs(rows) do
            for index, gap in ipairs(gaps) do
                first.CFrame = CFrame.new(160, floorTop - 0.5, 153 + row.off)
                second.CFrame = CFrame.new(160, floorTop - 0.5, 173 + gap + row.off)
                task.wait(0.4)
                local a = Vector3.new(160, queryY, 153 + row.off)
                local b = Vector3.new(160, queryY, 175 + row.off)
                local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
                local still = service:CreatePath({ AgentRadius = 2, AgentCanJump = false })
                local nearFace = 163 + row.off
                local farFace = 163 + gap + row.off
                local function supported(point)
                    local z = point.Z
                    return math.abs(point.X - 160) <= 28.001
                        and ((z >= nearFace - 20 - 0.002 and z <= nearFace + 0.002)
                            or (z >= farFace - 0.002 and z <= farFace + 20 + 0.002))
                end
                for _, reverse in ipairs({false, true}) do
                    local from, to = reverse and b or a, reverse and a or b
                    local id = row.off .. "-" .. gap .. "-" .. tostring(reverse)
                    no_path(still, from, to)
                    if row.ok[index] then
                        local points = route(p, from, to)
                        assert_endpoints(points, Vector3.new(160, 2001, reverse and 175 + row.off or 153 + row.off), Vector3.new(160, 2001, reverse and 153 + row.off or 175 + row.off))
                        local jumps, landing = 0, nil
                        for i, wp in ipairs(points) do
                            assert(supported(wp.Position), id .. " support " .. i .. " " .. tostring(wp.Position))
                            if wp.Action == Enum.PathWaypointAction.Jump then
                                assert(wp.Label == "Jump", id .. " jump label")
                                jumps = jumps + 1
                                landing = i
                            else
                                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
                            end
                        end
                        assert(jumps == 1 and landing and landing > 1 and landing < #points, id .. " jumps " .. jumps)
                    else
                        no_path(p, from, to)
                    end
                end
            end
        end
    "#,
            1600,
        );
    }

    #[test]
    fn floor_gap_grid_planes_shift_reach_boundary() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local first = box(160, floorTop - 0.5, 153.5, 60, 1, 20)
        local second = box(160, floorTop - 0.5, 173.5, 60, 1, 20)
        local a = Vector3.new(160, queryY, 153.5)
        local b = Vector3.new(160, queryY, 175.5)
        local gaps = { 0, 6.5, 7, 7.5 }
        local expected = { true, true, true, false }
        for index, gap in ipairs(gaps) do
            second.CFrame = CFrame.new(160, floorTop - 0.5, 173.5 + gap)
            task.wait(0.4)
            local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
            local still = service:CreatePath({ AgentRadius = 2, AgentCanJump = false })
            for _, reverse in ipairs({false, true}) do
                local from, to = reverse and b or a, reverse and a or b
                local id = gap .. "-" .. tostring(reverse)
                if expected[index] then
                    local points = route(p, from, to)
                    assert_endpoints(points, Vector3.new(160, 2001, reverse and 175.5 or 153.5), Vector3.new(160, 2001, reverse and 153.5 or 175.5))
                    if gap > 0 then
                        local jumps = 0
                        for _, wp in ipairs(points) do
                            if wp.Action == Enum.PathWaypointAction.Jump then
                                assert(wp.Label == "Jump", id .. " jump label")
                                jumps = jumps + 1
                            else
                                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action")
                            end
                        end
                        assert(jumps == 1, id .. " jumps " .. jumps)
                        no_path(still, from, to)
                    else
                        route(still, from, to)
                    end
                else
                    no_path(p, from, to)
                    no_path(still, from, to)
                end
            end
        end
    "#,
            800,
        );
    }

    #[test]
    fn floor_gap_grid_planes_handle_negative_reversed_and_cross_axes() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local first = box(160, floorTop - 0.5, 160, 60, 1, 20)
        local second = box(160, floorTop - 0.5, 160, 60, 1, 20)
        local cases = {
            { axis = "z", nearFace = 163, farFace = 170, ok = false },
            { axis = "z", nearFace = 163.25, farFace = 170.5, ok = true },
            { axis = "z", nearFace = 163.75, farFace = 171, ok = false },
            { axis = "z", nearFace = -163, farFace = -170, ok = false },
            { axis = "z", nearFace = -163.25, farFace = -170.5, ok = true },
            { axis = "z", nearFace = -163.75, farFace = -171, ok = false },
            { axis = "x", nearFace = 163, farFace = 170, ok = false },
            { axis = "x", nearFace = 163.25, farFace = 170.5, ok = true },
            { axis = "x", nearFace = 163.75, farFace = 171, ok = false },
            { axis = "x", nearFace = -163, farFace = -170, ok = false },
            { axis = "x", nearFace = -163.25, farFace = -170.5, ok = true },
            { axis = "x", nearFace = -163.75, farFace = -171, ok = false },
        }
        for _, case in ipairs(cases) do
            local direction = case.farFace > case.nearFace and 1 or -1
            local startNear = case.nearFace - direction * 20
            local startFar = case.nearFace
            local endNear = case.farFace
            local endFar = case.farFace + direction * 20
            local startCoord = case.nearFace - direction * 10
            local finishCoord = case.farFace + direction * 10
            local a, b
            if case.axis == "z" then
                first.Size = Vector3.new(60, 1, 20)
                second.Size = Vector3.new(60, 1, 20)
                first.CFrame = CFrame.new(160, floorTop - 0.5, (startNear + startFar) * 0.5)
                second.CFrame = CFrame.new(160, floorTop - 0.5, (endNear + endFar) * 0.5)
                a = Vector3.new(160, queryY, startCoord)
                b = Vector3.new(160, queryY, finishCoord)
            else
                first.Size = Vector3.new(20, 1, 60)
                second.Size = Vector3.new(20, 1, 60)
                first.CFrame = CFrame.new((startNear + startFar) * 0.5, floorTop - 0.5, 160)
                second.CFrame = CFrame.new((endNear + endFar) * 0.5, floorTop - 0.5, 160)
                a = Vector3.new(startCoord, queryY, 160)
                b = Vector3.new(finishCoord, queryY, 160)
            end
            task.wait(0.4)
            local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
            local still = service:CreatePath({ AgentRadius = 2, AgentCanJump = false })
            for _, reverse in ipairs({false, true}) do
                local from, to = reverse and b or a, reverse and a or b
                local id = case.axis .. "-" .. case.nearFace .. "-" .. case.farFace .. "-" .. tostring(reverse)
                no_path(still, from, to)
                if case.ok then
                    local points = route(p, from, to)
                    assert_endpoints(points, Vector3.new(from.X, 2001, from.Z), Vector3.new(to.X, 2001, to.Z))
                    local jumps = 0
                    for _, wp in ipairs(points) do
                        if wp.Action == Enum.PathWaypointAction.Jump then
                            assert(wp.Label == "Jump", id .. " jump label")
                            jumps = jumps + 1
                        else
                            assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action")
                        end
                    end
                    assert(jumps == 1, id .. " jumps " .. jumps)
                else
                    no_path(p, from, to)
                end
            end
        end
    "#,
            1200,
        );
    }

    #[test]
    fn floor_gap_clear_z_lanes_follow_grid_aligned_spacing() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(160, floorTop - 0.5, 153, 60, 1, 20)
        local second = box(160, floorTop - 0.5, 177, 60, 1, 20)
        local a, b = Vector3.new(160, queryY, 153), Vector3.new(160, queryY, 175)
        local function near(q, x, z)
            return math.abs(q.X - x) <= 0.002
                and math.abs(q.Y - 2001) <= 0.001
                and math.abs(q.Z - z) <= 0.002
        end
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        for _, gap in ipairs({4, 6}) do
            second.CFrame = CFrame.new(160, floorTop - 0.5, 177 + (gap - 4))
            task.wait(0.4)
            local points = route(p, a, b)
            local id = gap .. "-true"
            assert(#points == 6, id .. " count " .. #points)
            assert_actions(points, { "W", "W", "W", "J", "W", "W" })
            assert(near(points[1].Position, 160, 153), id .. " 1")
            assert(near(points[2].Position, 160.2849884033203, 156.98983764648438), id .. " 2 " .. tostring(points[2].Position))
            assert(near(points[3].Position, 160.5, 160), id .. " 3 " .. tostring(points[3].Position))
            local jumpZ = gap == 4 and 168 or 170
            local midX = gap == 4 and 160.2150115966797 or 160.10198974609375
            local midZ = gap == 4 and 171.98983764648438 or 173.9801483154297
            assert(near(points[4].Position, 160.5, jumpZ), id .. " 4 " .. tostring(points[4].Position))
            assert(near(points[5].Position, midX, midZ), id .. " 5 " .. tostring(points[5].Position))
            assert(near(points[6].Position, 160, 175), id .. " 6")
            local reverse = route(p, b, a)
            local rid = gap .. "-reverse"
            assert(#reverse == 4 + (gap == 4 and 3 or 2), rid .. " count " .. #reverse)
            assert_actions(reverse, gap == 4 and { "W", "W", "W", "J", "W", "W", "W" } or { "W", "W", "J", "W", "W", "W" })
            assert(near(reverse[1].Position, 160, 175), rid .. " 1")
            local takeoff = gap == 4 and reverse[3] or reverse[2]
            assert(near(takeoff.Position, 160.5, gap == 4 and 170 or 172), rid .. " takeoff")
            local jumpIndex = gap == 4 and 4 or 3
            assert(near(reverse[jumpIndex].Position, 160.5, 162), rid .. " jump " .. tostring(reverse[jumpIndex].Position))
            assert(near(reverse[#reverse].Position, 160, 153), rid .. " end")
        end
    "#,
            400,
        );
    }

    #[test]
    fn floor_gap_clear_x_lanes_follow_phase_shifted_spacing() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(-153.03125, floorTop - 0.5, 160, 20, 1, 60)
        box(-180.03125, floorTop - 0.5, 160, 20, 1, 60)
        local a, b = Vector3.new(-153, queryY, 160), Vector3.new(-175, queryY, 160)
        local function near(q, x, z)
            return math.abs(q.X - x) <= 0.002
                and math.abs(q.Y - 2001) <= 0.001
                and math.abs(q.Z - z) <= 0.002
        end
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local points = route(p, a, b)
        assert(#points == 7, "count " .. #points)
        assert_actions(points, { "W", "W", "W", "W", "J", "W", "W" })
        assert(near(points[1].Position, -153, 160), "1")
        assert(near(points[2].Position, -156.99221801757812, 159.75048828125), "2 " .. tostring(points[2].Position))
        assert(near(points[3].Position, -160.9844207763672, 159.5009765625), "3 " .. tostring(points[3].Position))
        assert(near(points[4].Position, -161, 159.5), "4 " .. tostring(points[4].Position))
        assert(near(points[5].Position, -171, 159.5), "5 " .. tostring(points[5].Position))
        assert(near(points[6].Position, -174.9691162109375, 159.9961395263672), "6 " .. tostring(points[6].Position))
        assert(near(points[7].Position, -175, 160), "7")
        local reverse = route(p, b, a)
        assert(#reverse == 6, "reverse count " .. #reverse)
        assert_actions(reverse, { "W", "W", "J", "W", "W", "W" })
        assert(near(reverse[1].Position, -175, 160), "r1")
        assert(near(reverse[2].Position, -173, 159.5), "r2 " .. tostring(reverse[2].Position))
        assert(near(reverse[3].Position, -163, 159.5), "r3 " .. tostring(reverse[3].Position))
        assert(near(reverse[4].Position, -159.00498962402344, 159.6997528076172), "r4 " .. tostring(reverse[4].Position))
        assert(near(reverse[5].Position, -155.00997924804688, 159.89950561523438), "r5 " .. tostring(reverse[5].Position))
        assert(near(reverse[6].Position, -153, 160), "r6")
    "#,
            400,
        );
    }

    #[test]
    fn floor_gap_jump_stays_inside_a_narrow_strip() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(160, floorTop - 0.5, 153, 4.5, 1, 20)
        box(160, floorTop - 0.5, 177, 4.5, 1, 20)
        local a, b = Vector3.new(160, queryY, 153), Vector3.new(160, queryY, 175)
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local points = route(p, a, b)
        assert_endpoints(points, Vector3.new(160, 2001, 153), Vector3.new(160, 2001, 175))
        local jumps = 0
        for i, wp in ipairs(points) do
            assert(math.abs(wp.Position.X - 160) <= 0.501, i .. " x " .. tostring(wp.Position.X))
            if wp.Action == Enum.PathWaypointAction.Jump then
                assert(wp.Label == "Jump", i .. " jump label")
                assert(wp.Position.X == 160.5 and points[i - 1].Position.X == 160.5, i .. " lane")
                jumps = jumps + 1
            else
                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", i .. " action")
            end
        end
        assert(jumps == 1, "jumps " .. jumps)
    "#,
            300,
        );
    }

    #[test]
    fn floor_gap_grid_rule_keeps_obstruction_and_rotated_controls() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local first = box(160, floorTop - 0.5, 153.25, 60, 1, 20)
        local second = box(160, floorTop - 0.5, 180.5, 60, 1, 20)
        local a = Vector3.new(160, queryY, 153.25)
        local b = Vector3.new(160, queryY, 175.25)
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        route(p, a, b)
        route(p, b, a)
        local wall = box(160, floorTop + 10, 166.875, 64, 20, 4)
        no_path(p, a, b)
        no_path(p, b, a)
        wall:Destroy()
        task.wait()
        route(p, a, b)
        local roof = box(160, floorTop + 8, 166.875, 64, 10, 10)
        no_path(p, a, b)
        no_path(p, b, a)
        roof:Destroy()
        first:Destroy()
        second:Destroy()
        task.wait(0.4)
        local half = math.sqrt(2) * 10
        local left = box(160, floorTop - 0.5, 163.25 - half, 20, 1, 20)
        left.CFrame = CFrame.new(160, floorTop - 0.5, 163.25 - half) * CFrame.Angles(0, math.pi / 4, 0)
        local right = box(160, floorTop - 0.5, 170.5 + half, 20, 1, 20)
        right.CFrame = CFrame.new(160, floorTop - 0.5, 170.5 + half) * CFrame.Angles(0, math.pi / 4, 0)
        task.wait(0.4)
        local c = Vector3.new(160, queryY, 150)
        local d = Vector3.new(160, queryY, 185)
        no_path(p, c, d)
        right.CFrame = CFrame.new(160, floorTop - 0.5, 169.25 + half) * CFrame.Angles(0, math.pi / 4, 0)
        task.wait(0.4)
        route(p, c, d)
        route(p, d, c)
    "#,
            600,
        );
    }

    #[test]
    fn floor_gap_clear_directions_ignore_translation_z_rounding() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.75
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        for _, z in ipairs({ 160, 1568, 1696, 3680, 3936, 4768 }) do
            for _, shift in ipairs({ -0.125, 0.125 }) do
                local left = box(-153 + shift, floorTop - 0.5, z, 20, 1, 60)
                local right = box(-180 + shift, floorTop - 0.5, z, 20, 1, 60)
                task.wait(0.4)
                local a = Vector3.new(-153 + shift, queryY, z)
                local b = Vector3.new(-175 + shift, queryY, z)
                local id = string.format("z=%d shift=%.3f", z, shift)
                local forward = route(p, a, b)
                assert(#forward == 6, id .. " forward count " .. #forward)
                assert_endpoints(forward, a, b)
                assert_actions(forward, { "W", "W", "W", "J", "W", "W" })
                local reverse = route(p, b, a)
                assert(#reverse == 6, id .. " reverse count " .. #reverse)
                assert_endpoints(reverse, b, a)
                assert_actions(reverse, { "W", "W", "J", "W", "W", "W" })
                left:Destroy()
                right:Destroy()
                task.wait(0.1)
            end
        end
    "#,
            600,
        );
    }

    #[test]
    fn floor_gap_overhead_ceiling_detours_laterally_and_rejects_full_width() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local leftX = -153
        local rightX = -180
        local shift = 0.5
        local z = -160
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local function near(a, b) return math.abs(a - b) <= 0.002 end
        local function check(id, path, a, b, lane, marker, count)
            local points = route(path, a, b)
            assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
            assert(#points == count, id .. " count " .. #points)
            local jumps = 0
            for i, wp in ipairs(points) do
                assert(near(wp.Position.Y, 2001), id .. " y " .. i)
                if wp.Action == Enum.PathWaypointAction.Jump then
                    assert(wp.Label == "Jump", id .. " jump label")
                    assert(near(wp.Position.X, marker), id .. " marker " .. tostring(wp.Position.X))
                    assert(near(wp.Position.Z, lane), id .. " lane " .. tostring(wp.Position.Z))
                    jumps = jumps + 1
                else
                    assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
                end
            end
            assert(jumps == 1, id .. " jumps " .. jumps)
        end
        local function setup(width)
            local left = box(leftX + shift, floorTop - 0.5, z, 20, 1, 60)
            local right = box(rightX + shift, floorTop - 0.5, z, 20, 1, 60)
            local ceiling = box(-166, 2011.625, z, 14, 1, width)
            task.wait(0.3)
            return left, right, ceiling
        end
        local a = Vector3.new(leftX + shift, queryY, z)
        local b = Vector3.new(rightX + 5 + shift, queryY, z)
        for _, case in ipairs({
            { width = 6, lane = -163.5, forward = 7, reverse = 7 },
            { width = 14, lane = -167.5, forward = 8, reverse = 8 },
            { width = 50, lane = -185.5, forward = 16, reverse = 16 },
        }) do
            local left, right, ceiling = setup(case.width)
            local id = "width=" .. case.width
            check(id, p, a, b, case.lane, -170, case.forward)
            check(id .. "-reverse", p, b, a, case.lane, -162, case.reverse)
            ceiling.CFrame = CFrame.new(-166, 2012.125, z)
            task.wait(0.3)
            check(id .. "-raised", p, a, b, case.lane, -170, case.forward)
            check(id .. "-raised-reverse", p, b, a, case.lane, -162, case.reverse)
            ceiling:Destroy()
            left:Destroy()
            right:Destroy()
            task.wait(0.3)
        end
        for _, width in ipairs({ 64 }) do
            local left, right, ceiling = setup(width)
            no_path(p, a, b)
            no_path(p, b, a)
            ceiling.CFrame = CFrame.new(-166, 2012.125, z)
            task.wait(0.3)
            no_path(p, a, b)
            no_path(p, b, a)
            ceiling:Destroy()
            left:Destroy()
            right:Destroy()
            task.wait(0.3)
        end
        local left, right, ceiling = setup(6)
        ceiling.CFrame = CFrame.new(-166, 2011.625, -145)
        task.wait(0.3)
        local clear = route(p, a, b)
        assert_endpoints(clear, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
        assert(#clear == 6, "off-lane control count " .. #clear)
        for i, wp in ipairs(clear) do
            if wp.Action == Enum.PathWaypointAction.Jump then
                assert(near(wp.Position.Z, -160.5), "off-lane control lane " .. tostring(wp.Position.Z))
            end
        end
        ceiling:Destroy()
        left:Destroy()
        right:Destroy()
        task.wait(0.3)
        local vLeft = box(leftX + shift, floorTop - 0.5, 600, 20, 1, 60)
        local vRight = box(rightX + shift, floorTop - 0.5, 600, 20, 1, 60)
        local vCeiling = box(-166, 2011.625, 600, 14, 1, 14)
        task.wait(0.3)
        local va = Vector3.new(leftX + shift, queryY, 600)
        local vb = Vector3.new(rightX + 5 + shift, queryY, 600)
        check("vertical-zero", p, va, vb, 592.5, -170, 8)
        check("vertical-zero-reverse", p, vb, va, 592.5, -162, 8)
        vCeiling.CFrame = CFrame.new(-166, 2012.125, 600)
        task.wait(0.3)
        check("vertical-half", p, va, vb, 592.5, -170, 8)
        check("vertical-half-reverse", p, vb, va, 592.5, -162, 8)
        vCeiling.CFrame = CFrame.new(-166, 2011.625, 600)
        task.wait(0.3)
        check("vertical-return", p, va, vb, 592.5, -170, 8)
        check("vertical-return-reverse", p, vb, va, 592.5, -162, 8)
        vCeiling.CFrame = CFrame.new(-166, 2011.625 + 0.19921875, 600)
        task.wait(0.3)
        check("vertical-delta", p, va, vb, 592.5, -170, 8)
        check("vertical-delta-reverse", p, vb, va, 592.5, -162, 8)
        vCeiling.CFrame = CFrame.new(-166, 2011.625 + 0.2001953125, 600)
        task.wait(0.3)
        check("vertical-above", p, va, vb, 592.5, -170, 8)
        check("vertical-above-reverse", p, vb, va, 592.5, -162, 8)
        vCeiling:Destroy()
        vLeft:Destroy()
        vRight:Destroy()
        task.wait(0.3)
        local fLeft = box(leftX + shift, floorTop - 0.5, 7936, 20, 1, 60)
        local fRight = box(rightX + shift, floorTop - 0.5, 7936, 20, 1, 60)
        local fCeiling = box(-166, 2011.625 + 0.19921875, 7936, 14, 1, 14)
        task.wait(0.3)
        local fa = Vector3.new(leftX + shift, floorTop + 0.75, 7936)
        local fb = Vector3.new(rightX + 5 + shift, floorTop + 0.75, 7936)
        check("vertical-fresh", p, fa, fb, 7928.5, -170, 8)
        check("vertical-fresh-reverse", p, fb, fa, 7928.5, -162, 8)
        fCeiling:Destroy()
        fLeft:Destroy()
        fRight:Destroy()
        task.wait(0.3)
        local narrowLeft = box(leftX + shift, floorTop - 0.5, 400, 20, 1, 8)
        local narrowRight = box(rightX + shift, floorTop - 0.5, 400, 20, 1, 8)
        local narrowCeiling = box(-166, 2011.625, 400, 14, 1, 10)
        task.wait(0.3)
        local c = Vector3.new(leftX + shift, queryY, 400)
        local d = Vector3.new(rightX + 5 + shift, queryY, 400)
        no_path(p, c, d)
        no_path(p, d, c)
        narrowCeiling:Destroy()
        narrowLeft:Destroy()
        narrowRight:Destroy()
        task.wait(0.2)
    "#,
            1200,
        );
    }

    #[test]
    fn floor_gap_overhead_ceiling_detours_on_swapped_axis() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local x = -160
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local function near(a, b) return math.abs(a - b) <= 0.002 end
        local function check(id, path, a, b, lane, marker, count)
            local points = route(path, a, b)
            assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
            assert(#points == count, id .. " count " .. #points)
            local jumps = 0
            for i, wp in ipairs(points) do
                assert(near(wp.Position.Y, 2001), id .. " y " .. i)
                if wp.Action == Enum.PathWaypointAction.Jump then
                    assert(wp.Label == "Jump", id .. " jump label")
                    assert(near(wp.Position.Z, marker), id .. " marker " .. tostring(wp.Position.Z))
                    assert(near(wp.Position.X, lane), id .. " lane " .. tostring(wp.Position.X))
                    jumps = jumps + 1
                else
                    assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
                end
            end
            assert(jumps == 1, id .. " jumps " .. jumps)
        end
        local first = box(x, floorTop - 0.5, 153.5, 60, 1, 20)
        local second = box(x, floorTop - 0.5, 180.5, 60, 1, 20)
        local ceiling = box(x, 2011.625, 166, 6, 1, 14)
        task.wait(0.3)
        local a = Vector3.new(x, queryY, 153.5)
        local b = Vector3.new(x, queryY, 175.5)
        check("z-axis", p, a, b, -156.5, 171, 7)
        check("z-axis-reverse", p, b, a, -156.5, 163, 7)
        ceiling.CFrame = CFrame.new(x, 2012.125, 166)
        task.wait(0.3)
        check("z-axis-raised", p, a, b, -156.5, 171, 7)
        check("z-axis-raised-reverse", p, b, a, -156.5, 163, 7)
        ceiling.Size = Vector3.new(64, 1, 14)
        task.wait(0.3)
        no_path(p, a, b)
        no_path(p, b, a)
        ceiling:Destroy()
        task.wait(0.2)
        local narrowFirst = box(x, floorTop - 0.5, 553.5, 8, 1, 20)
        local narrowSecond = box(x, floorTop - 0.5, 580.5, 8, 1, 20)
        local narrowCeiling = box(x, 2011.625, 566, 10, 1, 14)
        task.wait(0.3)
        local c = Vector3.new(x, queryY, 553.5)
        local d = Vector3.new(x, queryY, 575.5)
        no_path(p, c, d)
        no_path(p, d, c)
        narrowCeiling:Destroy()
        narrowFirst:Destroy()
        narrowSecond:Destroy()
        first:Destroy()
        second:Destroy()
        task.wait(0.2)
    "#,
            800,
        );
    }

    #[test]
    fn floor_gap_overhead_detour_lanes_follow_cell_quantization() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local function near(a, b) return math.abs(a - b) <= 0.002 end
        local function check(id, a, b, lane, count)
            local points = route(p, a, b)
            assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
            assert(#points == count, id .. " count " .. #points)
            local jumps = 0
            for i, wp in ipairs(points) do
                if wp.Action == Enum.PathWaypointAction.Jump then
                    assert(wp.Label == "Jump", id .. " jump label")
                    assert(near(wp.Position.Z, lane), id .. " lane " .. tostring(wp.Position.Z))
                    jumps = jumps + 1
                else
                    assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
                end
            end
            assert(jumps == 1, id .. " jumps " .. jumps)
        end
        local left = box(-152.5, floorTop - 0.5, -160, 20, 1, 60)
        local right = box(-179.5, floorTop - 0.5, -160, 20, 1, 60)
        local ceiling = box(-166, 2011.625, -158.25, 14, 1, 6)
        task.wait(0.3)
        local a = Vector3.new(-152.5, queryY, -160)
        local b = Vector3.new(-174.5, queryY, -160)
        check("lower-fraction", a, b, -162.5, 6)
        check("lower-fraction-reverse", b, a, -162.5, 6)
        ceiling:Destroy()
        left:Destroy()
        right:Destroy()
        task.wait(0.2)
        left = box(-152.5, floorTop - 0.5, 7168, 20, 1, 60)
        right = box(-179.5, floorTop - 0.5, 7168, 20, 1, 60)
        ceiling = box(-166, 2011.625, 7165.25, 14, 1, 6)
        task.wait(0.3)
        a = Vector3.new(-152.5, floorTop + 0.75, 7168)
        b = Vector3.new(-174.5, floorTop + 0.75, 7168)
        check("upper-fraction", a, b, 7161.5, 7)
        check("upper-fraction-reverse", b, a, 7161.5, 7)
    "#,
            500,
        );
    }

    #[test]
    fn floor_gap_default_lanes_follow_mirrored_grid_phase() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.75
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local function near(a, b) return math.abs(a - b) <= 0.002 end
        local function check(id, a, b, lane)
            local points = route(p, a, b)
            assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
            assert(#points == 7, id .. " count " .. #points)
            assert_actions(points, { "W", "W", "W", "J", "W", "W", "W" })
            assert(near(points[4].Position.X, lane), id .. " lane " .. tostring(points[4].Position.X))
        end
        box(6912, floorTop - 0.5, -152.5, 60, 1, 20)
        box(6912, floorTop - 0.5, -179.5, 60, 1, 20)
        box(7040, floorTop - 0.5, -152.25, 60, 1, 20)
        box(7040, floorTop - 0.5, -179.25, 60, 1, 20)
        box(7168, floorTop - 0.5, -151.75, 60, 1, 20)
        box(7168, floorTop - 0.5, -178.75, 60, 1, 20)
        box(-152.5, floorTop - 0.5, 6912, 20, 1, 60)
        box(-179.5, floorTop - 0.5, 6912, 20, 1, 60)
        box(160, floorTop - 0.5, 153, 60, 1, 20)
        box(160, floorTop - 0.5, 179, 60, 1, 20)
        task.wait(0.3)
        local a = Vector3.new(6912, queryY, -152.5)
        local b = Vector3.new(6912, queryY, -179.5)
        check("z-far-forward", a, b, 6911.5)
        check("z-far-reverse", b, a, 6911.5)
        a = Vector3.new(7040, queryY, -152.25)
        b = Vector3.new(7040, queryY, -179.25)
        check("z-grid25-forward", a, b, 7039.5)
        check("z-grid25-reverse", b, a, 7039.5)
        a = Vector3.new(7168, queryY, -151.75)
        b = Vector3.new(7168, queryY, -178.75)
        check("z-grid75-forward", a, b, 7167.5)
        check("z-grid75-reverse", b, a, 7167.5)
        local c = Vector3.new(-152.5, queryY, 6912)
        local d = Vector3.new(-179.5, queryY, 6912)
        local points = route(p, c, d)
        assert_endpoints(points, Vector3.new(c.X, 2001, c.Z), Vector3.new(d.X, 2001, d.Z))
        assert_actions(points, { "W", "W", "W", "J", "W", "W", "W" })
        assert(near(points[4].Position.Z, 6911.5), "x-far-forward lane " .. tostring(points[4].Position.Z))
        points = route(p, d, c)
        assert_endpoints(points, Vector3.new(d.X, 2001, d.Z), Vector3.new(c.X, 2001, c.Z))
        assert_actions(points, { "W", "W", "W", "J", "W", "W", "W" })
        assert(near(points[4].Position.Z, 6911.5), "x-far-reverse lane " .. tostring(points[4].Position.Z))
        for _, x in ipairs({ 159.25, 159.75 }) do
            local e = Vector3.new(x, queryY, 153)
            local f = Vector3.new(x, queryY, 175)
            local nearPoints = route(p, e, f)
            assert_endpoints(nearPoints, Vector3.new(e.X, 2001, e.Z), Vector3.new(f.X, 2001, f.Z))
            assert(#nearPoints == 6, "z-near-" .. x .. " count " .. #nearPoints)
            assert_actions(nearPoints, { "W", "W", "W", "J", "W", "W" })
            assert(near(nearPoints[4].Position.X, 159.5), "z-near-" .. x .. " lane " .. tostring(nearPoints[4].Position.X))
        end
    "#,
            400,
        );
    }

    #[test]
    fn floor_gap_high_overhead_blocks_negative_mirrored_directions() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.75
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local function near(a, b) return math.abs(a - b) <= 0.002 end
        local scenes = {
            { sign = 1, dx = 0, forward = false, reverse = true },
            { sign = 1, dx = -5, forward = true, reverse = true },
            { sign = 1, dx = 5, forward = false, reverse = true },
            { sign = 1, dx = -25, forward = true, reverse = true },
            { sign = 1, dx = 25, forward = true, reverse = true },
            { sign = -1, dx = 0, forward = true, reverse = false },
            { sign = -1, dx = -5, forward = true, reverse = false },
            { sign = -1, dx = 5, forward = true, reverse = true },
            { sign = -1, dx = -25, forward = true, reverse = true },
            { sign = -1, dx = 25, forward = true, reverse = true },
        }
        for index, item in ipairs(scenes) do
            local x = 6912 + (index - 1) * 128
            item.x = x
            box(x, floorTop - 0.5, -152.5 * item.sign, 60, 1, 20)
            box(x, floorTop - 0.5, -179.5 * item.sign, 60, 1, 20)
            box(x, 2030, (-166 + item.dx) * item.sign, 64, 1, 14)
        end
        box(-152.5, floorTop - 0.5, 7552, 20, 1, 60)
        box(-179.5, floorTop - 0.5, 7552, 20, 1, 60)
        box(-166, 2030, 7552, 14, 1, 6)
        box(-152.5, floorTop - 0.5, 7680, 20, 1, 60)
        box(-179.5, floorTop - 0.5, 7680, 20, 1, 60)
        box(-166, 2030, 7680, 14, 1, 64)
        task.wait(0.4)
        local function check_mirror(item)
            local a = Vector3.new(item.x, queryY, -152.5 * item.sign)
            local b = Vector3.new(item.x, queryY, -179.5 * item.sign)
            local id = "sign" .. item.sign .. "dx" .. item.dx
            if item.forward then
                local points = route(p, a, b)
                assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
                assert(#points == 7, id .. " forward count " .. #points)
                assert_actions(points, { "W", "W", "W", "J", "W", "W", "W" })
                assert(near(points[4].Position.X, item.x - 0.5), id .. " forward lane " .. tostring(points[4].Position.X))
            else
                no_path(p, a, b)
            end
            if item.reverse then
                local points = route(p, b, a)
                assert_endpoints(points, Vector3.new(b.X, 2001, b.Z), Vector3.new(a.X, 2001, a.Z))
                assert(#points == 7, id .. " reverse count " .. #points)
                assert_actions(points, { "W", "W", "W", "J", "W", "W", "W" })
                assert(near(points[4].Position.X, item.x - 0.5), id .. " reverse lane " .. tostring(points[4].Position.X))
            else
                no_path(p, b, a)
            end
        end
        for _, item in ipairs(scenes) do
            check_mirror(item)
        end
        local a = Vector3.new(-152.5, queryY, 7552)
        local b = Vector3.new(-174.5, queryY, 7552)
        local forward = route(p, a, b)
        assert_endpoints(forward, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
        assert(#forward == 7, "hc6 forward count " .. #forward)
        assert_actions(forward, { "W", "W", "W", "W", "J", "W", "W" })
        assert(near(forward[5].Position.Z, 7548.5), "hc6 forward lane " .. tostring(forward[5].Position.Z))
        local reverse = route(p, b, a)
        assert_endpoints(reverse, Vector3.new(b.X, 2001, b.Z), Vector3.new(a.X, 2001, a.Z))
        assert(#reverse == 6, "hc6 reverse count " .. #reverse)
        assert_actions(reverse, { "W", "W", "J", "W", "W", "W" })
        assert(near(reverse[3].Position.Z, 7551.5), "hc6 reverse lane " .. tostring(reverse[3].Position.Z))
        a = Vector3.new(-152.5, queryY, 7680)
        b = Vector3.new(-174.5, queryY, 7680)
        no_path(p, a, b)
        reverse = route(p, b, a)
        assert_endpoints(reverse, Vector3.new(b.X, 2001, b.Z), Vector3.new(a.X, 2001, a.Z))
        assert(#reverse == 6, "hc64 reverse count " .. #reverse)
        assert_actions(reverse, { "W", "W", "J", "W", "W", "W" })
        assert(near(reverse[3].Position.Z, 7679.5), "hc64 reverse lane " .. tostring(reverse[3].Position.Z))
    "#,
            400,
        );
    }

    #[test]
    fn floor_gap_overhead_height_boundary_allows_positive_travel_at_2013_5() {
        scene(
            r#"
        local floorTop = 2000.25
        local centerY = floorTop - 0.5
        local queryY = floorTop + 0.75
        local leftX = -153
        local rightX = -180
        local shift = 0.5
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local function near(a, b) return math.abs(a - b) <= 0.002 end
        local trials = {
            { y = 2013.125, reverse = false },
            { y = 2013.49, reverse = false },
            { y = 2013.5, reverse = true },
            { y = 2013.75, reverse = true },
            { y = 2013.875, reverse = true },
        }
        for i, trial in ipairs(trials) do
            local z = 6912 + (i - 1) * 256
            local left = box(leftX + shift, centerY, z, 20, 1, 60)
            local right = box(rightX + shift, centerY, z, 20, 1, 60)
            local ceiling = box(-166, trial.y, z, 14, 1, 64)
            task.wait(0.2)
            local a = Vector3.new(leftX + shift, queryY, z)
            local b = Vector3.new(rightX + 5 + shift, queryY, z)
            local id = tostring(trial.y)
            no_path(p, a, b)
            if trial.reverse then
                local points = route(p, b, a)
                assert(#points == 6, id .. " reverse count " .. #points)
                assert_actions(points, { "W", "W", "J", "W", "W", "W" })
                assert_endpoints(points, Vector3.new(b.X, 2001, z), Vector3.new(a.X, 2001, z))
                assert(near(points[2].Position.X, -172) and near(points[2].Position.Z, z - 0.5), id .. " reverse takeoff")
                assert(near(points[3].Position.X, -162) and near(points[3].Position.Z, z - 0.5), id .. " reverse marker")
            else
                no_path(p, b, a)
            end
            left:Destroy()
            right:Destroy()
            ceiling:Destroy()
            task.wait(0.2)
        end
    "#,
            800,
        );
    }

    #[test]
    fn floor_gap_low_ceiling_lanes_match_measured_offsets_both_directions() {
        scene(
            r#"
        local floorTop = 2000.25
        local centerY = floorTop - 0.5
        local queryY = floorTop + 0.75
        local leftSlabX = -152.5
        local rightSlabX = -179.5
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local function near(a, b) return math.abs(a - b) <= 0.002 end
        local function check(id, points, forward, a, b, lane, marker)
            assert(#points == #forward, id .. " count " .. #points)
            assert_actions(points, forward)
            assert_endpoints(points, Vector3.new(a.X, 2001, a.Z), Vector3.new(b.X, 2001, b.Z))
            local jumps = 0
            for i, wp in ipairs(points) do
                assert(near(wp.Position.Y, 2001), id .. " y " .. i)
                if wp.Action == Enum.PathWaypointAction.Jump then
                    assert(near(wp.Position.X, marker), id .. " marker " .. tostring(wp.Position.X))
                    assert(near(wp.Position.Z, lane), id .. " lane " .. tostring(wp.Position.Z))
                    jumps += 1
                end
            end
            assert(jumps == 1, id .. " jumps " .. jumps)
        end
        local trials = {
            { id = "offset-pos-6", z = 6912, offset = 2.25, depth = 6, lane = 6910.5,
                forward = { "W", "W", "W", "J", "W", "W" },
                reverse = { "W", "W", "J", "W", "W", "W" } },
            { id = "offset-neg-6", z = 6912, offset = -2.25, depth = 6, lane = 6905.5,
                forward = { "W", "W", "W", "W", "J", "W", "W" },
                reverse = { "W", "W", "W", "J", "W", "W", "W" } },
            { id = "offset-pos-14", z = 6912, offset = 4.25, depth = 14, lane = 6908.5,
                forward = { "W", "W", "W", "W", "J", "W", "W" },
                reverse = { "W", "W", "W", "J", "W", "W", "W" } },
            { id = "offset-neg-14", z = 6912, offset = -4.25, depth = 14, lane = 6915.5,
                forward = { "W", "W", "W", "W", "J", "W", "W" },
                reverse = { "W", "W", "W", "J", "W", "W", "W" } },
            { id = "lat-offset-neg1-25-d6", z = 7040, offset = -1.25, depth = 6, lane = 7034.5,
                forward = { "W", "W", "W", "W", "J", "W", "W" },
                reverse = { "W", "W", "W", "J", "W", "W", "W" } },
            { id = "lat-offset-neg2-75-d6", z = 7168, offset = -2.75, depth = 6, lane = 7161.5,
                forward = { "W", "W", "W", "W", "J", "W", "W" },
                reverse = { "W", "W", "W", "J", "W", "W", "W" } },
            { id = "lat-offset-neg2-25-d10", z = 7296, offset = -2.25, depth = 10, lane = 7287.5,
                forward = { "W", "W", "W", "W", "J", "W", "W", "W" },
                reverse = { "W", "W", "W", "W", "J", "W", "W", "W", "W" } },
            { id = "lane3", z = 8064, offset = -3.25, depth = 10, lane = 8054.5,
                forward = { "W", "W", "W", "W", "W", "J", "W", "W", "W" },
                reverse = { "W", "W", "W", "W", "J", "W", "W", "W", "W" } },
            { id = "lane5", z = 8320, offset = -4.25, depth = 10, lane = 8321.5,
                forward = { "W", "W", "W", "J", "W", "W" },
                reverse = { "W", "W", "J", "W", "W", "W" } },
            { id = "lat-offset-neg6-75-d14", z = 7424, offset = -6.75, depth = 14, lane = 7425.5,
                forward = { "W", "W", "W", "J", "W", "W" },
                reverse = { "W", "W", "J", "W", "W", "W" } },
        }
        for _, trial in ipairs(trials) do
            local left = box(leftSlabX, centerY, trial.z, 20, 1, 60)
            local right = box(rightSlabX, centerY, trial.z, 20, 1, 60)
            local ceiling = box(-166, 2011.625, trial.z + trial.offset, 14, 1, trial.depth)
            task.wait(0.2)
            local a = Vector3.new(leftSlabX, queryY, trial.z)
            local b = Vector3.new(-174.5, queryY, trial.z)
            check(trial.id, route(p, a, b), trial.forward, a, b, trial.lane, -170)
            check(trial.id .. "-reverse", route(p, b, a), trial.reverse, b, a, trial.lane, -162)
            left:Destroy()
            right:Destroy()
            ceiling:Destroy()
            task.wait(0.2)
        end
    "#,
            1600,
        );
    }
}
