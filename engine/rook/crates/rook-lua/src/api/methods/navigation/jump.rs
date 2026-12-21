use glam::{Vec2, Vec3, Vec3Swizzles};
use rook_dom::{Dom, InstanceId};
use rook_physics::{Filter, Physics, Region, part_box, part_shape};
use rook_types::{CFrame, PartShape};

use super::geometry::{Geometry, STEP, Support};
use super::search::Route;
use super::{Agent, WALK, jump_action};

const PARTS_MARGIN: f32 = 64.0;
const STEP_LIMIT: f32 = 2.0;
const JUMP_LIMIT: f32 = 6.0;
const FLOOR_GAP_LIMIT: f32 = 6.5;
const GAP_EPSILON: f32 = 0.02;
const GRID_GAP_LIMIT: f64 = 6.0;
const AXIS_ALIGNED_EPS: f32 = 1e-5;
const MAX_WAYPOINTS: usize = 20_000;
const EPS: f32 = 1e-4;

#[derive(Clone, Copy)]
struct Footprint {
    axis: Vec2,
    center: Vec2,
    half: Vec2,
}

impl Footprint {
    fn of(dom: &Dom, part: InstanceId) -> Option<Self> {
        let cf = dom
            .cframe_property(part, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        if !dom.is_a(part, "Part")
            || part_shape(dom, part) != PartShape::Block
            || cf.rotation.y_axis.xz().length_squared() > 1e-12
        {
            return None;
        }
        let axis = cf.rotation.x_axis.xz();
        if axis.length_squared() <= 1e-12 {
            return None;
        }
        let axis = axis.normalize();
        let size = dom.vector3_property(part, "Size")?;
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
    dom: &mut Dom,
    physics: &mut Physics,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
) -> Vec<PartInfo> {
    let reach = agent.radius + PARTS_MARGIN;
    let min_xz = start.xz().min(finish.xz()) - Vec2::splat(reach);
    let max_xz = start.xz().max(finish.xz()) + Vec2::splat(reach);
    let min = Vec3::new(min_xz.x, ground - 1.0, min_xz.y);
    let max = Vec3::new(max_xz.x, ground + JUMP_LIMIT + agent.height + 2.0, max_xz.y);
    let size = max - min;
    let center = min + size * 0.5;
    if !size.is_finite() || !center.is_finite() || size.min_element() <= 0.0 {
        return Vec::new();
    }
    let region = Region::Box {
        cframe: CFrame::from_position(center),
        size,
    };
    let filter = Filter {
        respect_can_collide: true,
        ..Filter::default()
    };
    let parts = physics.parts_in_bounds(dom, region, &filter, 0);
    let mut out = Vec::new();
    for part in parts {
        let Some((lo, hi)) = part_box(dom, part) else {
            continue;
        };
        let material = dom
            .enum_item_property(part, "Material")
            .unwrap_or("Plastic");
        out.push(PartInfo {
            id: part,
            lo,
            hi,
            material,
        });
    }
    out
}

fn collect_block(
    dom: &mut Dom,
    physics: &mut Physics,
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
        let Some(footprint) = Footprint::of(dom, info.id) else {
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
        let top_world = Geometry::read(dom, physics, &corners, agent, 0.0);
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

fn sample_space(points: &[Vec3], spacing: f32) -> Option<Vec<Vec3>> {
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
    let jump = jump_action();
    if block.low {
        let points = sample_space(&[start, finish], agent.waypoint_spacing)?;
        let supports = points
            .iter()
            .map(|&p| world.support(Vec3::new(p.x, ground, p.z)))
            .collect();
        let actions = vec![WALK; points.len()];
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
    let mut spaced = sample_space(&raw, agent.waypoint_spacing)?;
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
            WALK
        } else if on_top != previous_top {
            jump
        } else {
            WALK
        };
        actions.push(action);
        previous_top = on_top;
    }
    if offset.abs() <= EPS && actions.last() == Some(&jump) {
        points.push(finish);
        supports.push(world.support(finish));
        actions.push(WALK);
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
    let a_supported = supported(world, start.lerp(finish, a), ground);
    let b_supported = supported(world, start.lerp(finish, b), ground);
    if a_supported == b_supported {
        return None;
    }
    let (mut supported_t, mut unsupported_t) = if a_supported { (a, b) } else { (b, a) };
    for _ in 0..24 {
        let middle = (supported_t + unsupported_t) * 0.5;
        if supported(world, start.lerp(finish, middle), ground) {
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
        let is_supported = supported(world, start.lerp(finish, t), ground);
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
    dom: &Dom,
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
        let Some(footprint) = Footprint::of(dom, info.id) else {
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
    dom: &Dom,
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
    let near = supporting_face(dom, parts, ground, takeoff.xz(), axis, forward)?;
    let far = supporting_face(dom, parts, ground, landing.xz(), axis, !forward)?;
    Some((near.min(far), near.max(far)))
}

fn grid_gap_fits(a: f32, b: f32) -> bool {
    if !a.is_finite() || !b.is_finite() {
        return false;
    }
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    (hi.floor() as f64 - lo.ceil() as f64) <= GRID_GAP_LIMIT
}

fn floor_gap_lane(start: Vec3, finish: Vec3, takeoff: Vec3, landing: Vec3) -> Option<(Vec3, Vec3)> {
    let start2 = start.xz();
    let finish2 = finish.xz();
    let delta = finish2 - start2;
    let axis = if delta.y.abs() <= EPS && delta.x.abs() > EPS {
        0
    } else if delta.x.abs() <= EPS && delta.y.abs() > EPS {
        1
    } else {
        return None;
    };
    let lateral = 1 - axis;
    let lane = if lateral == 0 {
        start2[lateral].floor() + 0.5
    } else {
        start2[lateral].ceil() - 0.5
    };
    let forward = delta[axis] > 0.0;
    let boundary = takeoff.xz()[axis];
    let snapped = if forward {
        boundary.ceil() - 1.0
    } else {
        boundary.floor() + 1.0
    };
    if !lane.is_finite() || !snapped.is_finite() {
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

#[expect(clippy::too_many_arguments)]
fn floor_gap_route(
    dom: &mut Dom,
    physics: &mut Physics,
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
    let raw = Geometry::read(
        dom,
        physics,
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
    let raw_takeoff = start.lerp(finish, raw_takeoff_t);
    let raw_landing = start.lerp(finish, raw_landing_t);
    let gap = raw_takeoff.distance(raw_landing);
    if !gap.is_finite() || gap <= EPS {
        return None;
    }
    let exact = exact_gap_interval(dom, parts, ground, raw_takeoff, raw_landing);
    let fits = match exact {
        Some((lo, hi)) => grid_gap_fits(lo, hi),
        None => gap <= FLOOR_GAP_LIMIT + GAP_EPSILON,
    };
    if !fits {
        return None;
    }
    let takeoff = Vec3::new(
        start.lerp(finish, takeoff_t).x,
        ground,
        start.lerp(finish, takeoff_t).z,
    );
    let landing = Vec3::new(
        start.lerp(finish, landing_t).x,
        ground,
        start.lerp(finish, landing_t).z,
    );
    let jump = jump_action();
    let build = |takeoff: Vec3, landing: Vec3| -> Option<Route> {
        if !world.clear(start, takeoff) || !world.clear(landing, finish) {
            return None;
        }
        for part in parts {
            if part.hi.y <= ground + STEP || part.lo.y >= ground + agent.height + JUMP_LIMIT - EPS {
                continue;
            }
            let lo = Vec2::new(part.lo.x - agent.radius, part.lo.z - agent.radius);
            let hi = Vec2::new(part.hi.x + agent.radius, part.hi.z + agent.radius);
            if segment_hits_rect(takeoff.xz(), landing.xz(), lo, hi) {
                return None;
            }
        }
        let first = sample_space(&[start, takeoff], agent.waypoint_spacing)?;
        let second = sample_space(&[landing, finish], agent.waypoint_spacing)?;
        let landing_index = first.len();
        let mut points = first;
        points.extend(second);
        let mut supports = Vec::with_capacity(points.len());
        for &point in &points {
            let support = world.support(point)?;
            if (support.top - ground).abs() > EPS {
                return None;
            }
            supports.push(Some(support));
        }
        let mut actions = vec![WALK; points.len()];
        if landing_index >= points.len() {
            return None;
        }
        actions[landing_index] = jump;
        let cost: f32 = points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum();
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
    let base = build(takeoff, landing)?;
    if exact.is_some()
        && let Some((lane_takeoff, lane_landing)) = floor_gap_lane(start, finish, takeoff, landing)
        && let Some(route) = build(lane_takeoff, lane_landing)
    {
        return Some(route);
    }
    Some(base)
}

pub(super) fn find_route(
    dom: &mut Dom,
    physics: &mut Physics,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
    world: &Geometry,
) -> Option<Route> {
    if !start.is_finite() || !finish.is_finite() {
        return None;
    }
    let parts = collect_parts(dom, physics, start, finish, ground, agent);
    let Some(block) = collect_block(dom, physics, &parts, start, finish, ground, agent) else {
        return floor_gap_route(dom, physics, &parts, start, finish, ground, agent, world);
    };
    if !block.low && !agent.can_jump {
        return None;
    }
    if block.low {
        return build_route(&block, &parts, start, finish, ground, agent, world, 0.0);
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
        local ceiling = box(160, 2004.75, 160, 14, 1, 14)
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
        ceiling = box(160, 2004.75, 160, 14, 1, 14)
        for _, can in ipairs({ true, false }) do
            local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = can })
            no_path(p, a, b)
        end
    "#,
            600,
        );
    }

    #[test]
    fn unsupported_landing_rejects_narrow_top() {
        scene(
            r#"
        box(160, 1999.75, 160, 60, 1, 60)
        box(160, 2006.25, 152.5, 60, 12, 1)
        box(160, 2006.25, 167.5, 60, 12, 1)
        box(160, 2000.25 + 1, 160, 2, 2, 14)
        local a, b = Vector3.new(150, 2000.5, 160), Vector3.new(170, 2000.5, 160)
        for _, can in ipairs({ true, false }) do
            local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = can })
            no_path(p, a, b)
        end
        local open = box(512, 1999.75, 512, 60, 1, 60)
        local slim = box(512, 2000.25 + 1, 512, 2, 2, 14)
        task.wait()
        local c, d = Vector3.new(502, 2000.5, 512), Vector3.new(522, 2000.5, 512)
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        local points = route(p, c, d)
        assert_walk_only(points)
        assert(#points > 6)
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
    fn projected_floor_gap_routes_keep_clearance_across_reach_boundary() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        local first = box(155, floorTop + 20, 155, 12, 40, 8)
        local second = box(155, floorTop + 20, 173, 12, 40, 8)
        box(160, floorTop - 0.5, 153, 60, 1, 20)
        local third = box(160, floorTop - 0.5, 175, 60, 1, 20)
        local a, b = Vector3.new(149.5, queryY, 153), Vector3.new(149.5, queryY, 175)
        local function box_distance(p, x0, x1, z0, z1)
            local dx = math.max(x0 - p.X, 0, p.X - x1)
            local dz = math.max(z0 - p.Z, 0, p.Z - z1)
            return math.sqrt(dx * dx + dz * dz)
        end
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
                            assert(supported(wp.Position, gap), id .. " support " .. i .. " " .. tostring(wp.Position))
                            if wp.Action == Enum.PathWaypointAction.Jump then
                                assert(wp.Label == "Jump", id .. " jump label")
                                jumps = jumps + 1
                                landing = i
                            else
                                assert(wp.Action == Enum.PathWaypointAction.Walk and wp.Label == "Plastic", id .. " action " .. i)
                            end
                            if gap > 0 and i > 1 and i < #points then
                                local front = math.min(
                                    box_distance(wp.Position, first.Position.X - 6, first.Position.X + 6, first.Position.Z - 4, first.Position.Z + 4),
                                    box_distance(wp.Position, second.Position.X - 6, second.Position.X + 6, second.Position.Z - 4, second.Position.Z + 4)
                                )
                                assert(front >= 1.998, id .. " clearance " .. i .. " " .. tostring(front))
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
    fn floor_gap_negative_controls_reject_obstruction_and_missing_support() {
        scene(
            r#"
        local floorTop = 2000.25
        local queryY = floorTop + 0.25
        box(160, floorTop - 0.5, 153, 60, 1, 20)
        box(160, floorTop - 0.5, 177.5, 60, 1, 20)
        local a, b = Vector3.new(160, queryY, 153), Vector3.new(160, queryY, 175)
        local p = service:CreatePath({ AgentRadius = 2, AgentCanJump = true })
        route(p, a, b)
        local wall = box(160, floorTop + 3, 165.75, 4, 6, 4)
        no_path(p, a, b)
        no_path(p, b, a)
        wall:Destroy()
        task.wait()
        no_path(p, a, Vector3.new(160, queryY, 190))
        route(p, a, b)
        local roof = box(160, floorTop + 8, 165.75, 20, 10, 10)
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
                            assert(supported(wp.Position, gap), id .. " support " .. i .. " " .. tostring(wp.Position))
                            if wp.Action == Enum.PathWaypointAction.Jump then
                                assert(wp.Label == "Jump", id .. " jump label")
                                jumps = jumps + 1
                                landing = i
                            else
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
            local jumpZ = gap == 4 and 169 or 171
            local midX = gap == 4 and 160.16781616210938 or 160.0038604736328
            local midZ = gap == 4 and 172.98617553710938 or 174.9691162109375
            assert(near(points[4].Position, 160.5, jumpZ), id .. " 4 " .. tostring(points[4].Position))
            assert(near(points[5].Position, midX, midZ), id .. " 5 " .. tostring(points[5].Position))
            assert(near(points[6].Position, 160, 175), id .. " 6")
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
        assert(#points == 6, "count " .. #points)
        assert_actions(points, { "W", "W", "W", "W", "J", "W" })
        assert(near(points[1].Position, -153, 160), "1")
        assert(near(points[2].Position, -156.99221801757812, 159.75048828125), "2 " .. tostring(points[2].Position))
        assert(near(points[3].Position, -160.9844207763672, 159.5009765625), "3 " .. tostring(points[3].Position))
        assert(near(points[4].Position, -161, 159.5), "4 " .. tostring(points[4].Position))
        assert(near(points[5].Position, -172.03125, 159.5), "5 " .. tostring(points[5].Position))
        assert(near(points[6].Position, -175, 160), "6")
        local reverse = route(p, b, a)
        assert(#reverse == 6, "reverse count " .. #reverse)
        assert_actions(reverse, { "W", "W", "J", "W", "W", "W" })
        assert(near(reverse[1].Position, -175, 160), "r1")
        assert(near(reverse[2].Position, -173, 159.5), "r2 " .. tostring(reverse[2].Position))
        assert(near(reverse[3].Position, -161.03125, 159.5), "r3 " .. tostring(reverse[3].Position))
        assert(near(reverse[6].Position, -153, 160), "r6")
    "#,
            400,
        );
    }

    #[test]
    fn floor_gap_clear_lane_falls_back_to_centerline_when_lane_unsupported() {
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
            assert(math.abs(wp.Position.X - 160) <= 0.001, i .. " x " .. tostring(wp.Position.X))
            if wp.Action == Enum.PathWaypointAction.Jump then
                assert(wp.Label == "Jump", i .. " jump label")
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
        local wall = box(160, floorTop + 3, 166.875, 4, 6, 4)
        no_path(p, a, b)
        no_path(p, b, a)
        wall:Destroy()
        task.wait()
        route(p, a, b)
        local roof = box(160, floorTop + 8, 166.875, 20, 10, 10)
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
        right.CFrame = CFrame.new(160, floorTop - 0.5, 169.75 + half) * CFrame.Angles(0, math.pi / 4, 0)
        task.wait(0.4)
        route(p, c, d)
        route(p, d, c)
    "#,
            600,
        );
    }
}
