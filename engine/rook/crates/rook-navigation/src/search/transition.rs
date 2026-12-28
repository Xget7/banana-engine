use glam::{Vec2, Vec3, Vec3Swizzles};
use rook_dom::InstanceId;

use super::super::geometry::{Geometry, NavSnapshot, STEP, Support};
use super::super::{Action, Agent};
use super::endpoints::{Raised, Side};
use super::{Route, SEARCH_RADIUS, flat_route, space};

const EPS: f32 = 1e-4;
const STEP_LIMIT: f32 = 2.0;
const JUMP_LIMIT: f32 = 6.0;
const JUMP_MARGIN: f32 = 1.0;
const TAKEOFF_INSET: f32 = 1.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    XMin,
    XMax,
    ZMin,
    ZMax,
}

const FACES: [Face; 4] = [Face::ZMin, Face::ZMax, Face::XMin, Face::XMax];

fn outward(face: Face) -> Vec2 {
    match face {
        Face::XMin => Vec2::new(-1.0, 0.0),
        Face::XMax => Vec2::new(1.0, 0.0),
        Face::ZMin => Vec2::new(0.0, -1.0),
        Face::ZMax => Vec2::new(0.0, 1.0),
    }
}

fn face_point(raised: &Raised, face: Face) -> Vec2 {
    match face {
        Face::XMin => Vec2::new(raised.lo.x, raised.point.y),
        Face::XMax => Vec2::new(raised.hi.x, raised.point.y),
        Face::ZMin => Vec2::new(raised.point.x, raised.lo.z),
        Face::ZMax => Vec2::new(raised.point.x, raised.hi.z),
    }
}

fn face_lateral(face: Face, point: Vec2) -> f32 {
    match face {
        Face::XMin | Face::XMax => point.y,
        Face::ZMin | Face::ZMax => point.x,
    }
}

fn snap_half_grid(value: f32, sign: f32) -> f32 {
    let lower = (value - 0.5).floor() + 0.5;
    let delta = value - lower;
    if delta > 0.5 || (delta == 0.5 && sign > 0.0) {
        lower + 1.0
    } else {
        lower
    }
}

fn takeoff_point(
    raised: &Raised,
    face: Face,
    along: Vec2,
    side_face: bool,
    agent: &Agent,
) -> Option<Vec2> {
    let lo = Vec2::new(raised.lo.x + agent.radius, raised.lo.z + agent.radius);
    let hi = Vec2::new(raised.hi.x - agent.radius, raised.hi.z - agent.radius);
    if lo.x > hi.x + EPS || lo.y > hi.y + EPS {
        return None;
    }
    let inset = TAKEOFF_INSET;
    let outset = agent.radius + JUMP_MARGIN;
    let normal = outward(face);
    let lateral = if side_face {
        let start = raised.point;
        let target = along + normal * outset;
        let denominator = normal.dot(target - start);
        if !denominator.is_finite() || denominator.abs() <= EPS {
            return None;
        }
        let face_normal = normal.dot(face_point(raised, face));
        let takeoff_normal = face_normal - inset;
        let t = (takeoff_normal - normal.dot(start)) / denominator;
        let start_lateral = face_lateral(face, start);
        let end_lateral = face_lateral(face, target);
        let raw = start_lateral + (end_lateral - start_lateral) * t;
        if !raw.is_finite() {
            return None;
        }
        let sign = match face {
            Face::XMin | Face::XMax => -normal.x,
            Face::ZMin | Face::ZMax => normal.y,
        };
        snap_half_grid(raw, sign)
    } else {
        face_lateral(face, along)
    };
    let (lower, upper) = match face {
        Face::XMin | Face::XMax => (lo.y, hi.y),
        Face::ZMin | Face::ZMax => (lo.x, hi.x),
    };
    let lateral = lateral.clamp(lower, upper);
    let point = match face {
        Face::XMin => Vec2::new(raised.lo.x + inset, lateral),
        Face::XMax => Vec2::new(raised.hi.x - inset, lateral),
        Face::ZMin => Vec2::new(lateral, raised.lo.z + inset),
        Face::ZMax => Vec2::new(lateral, raised.hi.z - inset),
    };
    point.is_finite().then_some(point)
}

fn landing_point(raised: &Raised, face: Face, takeoff: Vec2, agent: &Agent) -> Option<Vec2> {
    let outset = agent.radius + JUMP_MARGIN;
    let point = match face {
        Face::XMin => Vec2::new(raised.lo.x - outset, takeoff.y),
        Face::XMax => Vec2::new(raised.hi.x + outset, takeoff.y),
        Face::ZMin => Vec2::new(takeoff.x, raised.lo.z - outset),
        Face::ZMax => Vec2::new(takeoff.x, raised.hi.z + outset),
    };
    point.is_finite().then_some(point)
}

fn hide_anchor(route: &mut Route, append: bool) -> Option<()> {
    let index = if append {
        route.points.len().checked_sub(2)?
    } else {
        1
    };
    if index == 0 || index + 1 >= route.points.len() {
        return None;
    }
    route.points.remove(index);
    route.supports.remove(index);
    route.actions.remove(index);
    Some(())
}

fn space_segment(
    route: &mut Route,
    start: usize,
    end: usize,
    world: &Geometry,
    ground: f32,
    spacing: f32,
) -> Option<()> {
    if end != start + 1 || end >= route.points.len() {
        return None;
    }
    let points = space(&[route.points[start], route.points[end]], spacing)?;
    let mut supports = Vec::with_capacity(points.len());
    for &point in &points {
        let support = world.support(point)?;
        if (support.top - ground).abs() > EPS {
            return None;
        }
        supports.push(Some(support));
    }
    let actions = vec![Action::Walk; points.len()];
    route.points.splice(start..=end, points);
    route.supports.splice(start..=end, supports);
    route.actions.splice(start..=end, actions);
    Some(())
}

fn side_face(raised: &Raised, side: &Side) -> Option<Face> {
    let point = side.point;
    let x_min = (point.x - raised.lo.x).abs() <= EPS;
    let x_max = (point.x - raised.hi.x).abs() <= EPS;
    let z_min = (point.y - raised.lo.z).abs() <= EPS;
    let z_max = (point.y - raised.hi.z).abs() <= EPS;
    match (x_min, x_max, z_min, z_max) {
        (true, false, false, false) => Some(Face::XMin),
        (false, true, false, false) => Some(Face::XMax),
        (false, false, true, false) => Some(Face::ZMin),
        (false, false, false, true) => Some(Face::ZMax),
        _ => None,
    }
}

fn attach_side(
    route: &mut Route,
    side: &Side,
    ground: f32,
    world: &Geometry,
    append: bool,
) -> Option<()> {
    let point = Vec3::new(side.point.x, ground, side.point.y);
    let support = world.support(point)?;
    if (support.top - ground).abs() > EPS {
        return None;
    }
    let edge = if append {
        *route.points.last()?
    } else {
        *route.points.first()?
    };
    let length = edge.distance(point);
    if !point.is_finite() || !length.is_finite() {
        return None;
    }
    if append {
        route.points.push(point);
        route.supports.push(Some(support));
        route.actions.push(Action::Walk);
    } else {
        route.points.insert(0, point);
        route.supports.insert(0, Some(support));
        route.actions.insert(0, Action::Walk);
    }
    route.cost += length;
    route.cost.is_finite().then_some(())
}

fn segment_hits_rect(a: Vec2, b: Vec2, lo: Vec2, hi: Vec2) -> bool {
    let mut enter = 0.0f32;
    let mut exit = 1.0f32;
    for axis in 0..2 {
        let d = b[axis] - a[axis];
        if d.abs() <= 1e-7 {
            if a[axis] < lo[axis] || a[axis] > hi[axis] {
                return false;
            }
        } else {
            let t0 = (lo[axis] - a[axis]) / d;
            let t1 = (hi[axis] - a[axis]) / d;
            enter = enter.max(t0.min(t1));
            exit = exit.min(t0.max(t1));
        }
    }
    enter <= exit
}

fn segment_clear(
    snapshot: &NavSnapshot,
    own: InstanceId,
    a: Vec2,
    b: Vec2,
    ground: f32,
    ceiling: f32,
    agent: &Agent,
) -> bool {
    if !a.is_finite() || !b.is_finite() {
        return false;
    }
    let pad = agent.radius + 0.5;
    let min_xz = a.min(b) - Vec2::splat(pad);
    let max_xz = a.max(b) + Vec2::splat(pad);
    let y_lo = ground - 1.0;
    let y_hi = ceiling.max(ground) + agent.height + 1.0;
    let min = Vec3::new(min_xz.x, y_lo, min_xz.y);
    let max = Vec3::new(max_xz.x, y_hi, max_xz.y);
    let size = max - min;
    let center = min + size * 0.5;
    if !size.is_finite() || !center.is_finite() || size.min_element() <= 0.0 {
        return false;
    }
    let parts = snapshot.parts_in_bounds(center - size * 0.5, center + size * 0.5, 0);
    for part in parts {
        if part.id == own {
            continue;
        }
        let Some((lo, hi)) = part.boxed() else {
            continue;
        };
        if hi.y <= ground + STEP || lo.y >= ceiling + agent.height - EPS {
            continue;
        }
        let lo = lo.xz() - Vec2::splat(agent.radius);
        let hi = hi.xz() + Vec2::splat(agent.radius);
        if segment_hits_rect(a, b, lo, hi) {
            return false;
        }
    }
    true
}

fn jump_cost(world: &Geometry, ground: f32, face_point: Vec2, landing: Vec2) -> Option<f32> {
    let mid = (face_point + landing) * 0.5;
    let gap_cost = world.cost(Vec3::new(mid.x, ground, mid.y));
    if !gap_cost.is_finite() {
        return None;
    }
    let cost = gap_cost * face_point.distance(landing);
    cost.is_finite().then_some(cost)
}

fn build_candidate(
    top_route: Route,
    ground_route: Route,
    start_on_top: bool,
    extra_cost: f32,
) -> Option<Route> {
    let cost = top_route.cost + ground_route.cost + extra_cost;
    if !cost.is_finite() {
        return None;
    }
    let jump = Action::Jump;
    if start_on_top {
        let mut points = top_route.points;
        let mut supports = top_route.supports;
        let mut actions = top_route.actions;
        let jump_index = points.len();
        points.extend(ground_route.points);
        supports.extend(ground_route.supports);
        if actions.len() < points.len() {
            actions.resize(points.len(), Action::Walk);
        }
        let slot = actions.get_mut(jump_index)?;
        *slot = jump;
        Some(Route {
            points,
            supports,
            actions,
            cost,
        })
    } else {
        let mut points = ground_route.points;
        let mut supports = ground_route.supports;
        let mut actions = ground_route.actions;
        let jump_index = points.len();
        points.extend(top_route.points);
        supports.extend(top_route.supports);
        if actions.len() < points.len() {
            actions.resize(points.len(), Action::Walk);
        }
        let slot = actions.get_mut(jump_index)?;
        *slot = jump;
        Some(Route {
            points,
            supports,
            actions,
            cost,
        })
    }
}

#[expect(clippy::too_many_arguments)]
fn low_route(
    snapshot: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    world: &Geometry,
    raised: &Raised,
    top_cost: f32,
    agent: &Agent,
) -> Option<Route> {
    let raised_floor = Vec3::new(raised.point.x, ground, raised.point.y);
    let other = if raised.start_on_top {
        Vec3::new(finish.x, ground, finish.z)
    } else {
        Vec3::new(start.x, ground, start.z)
    };
    let (from, to) = if raised.start_on_top {
        (raised_floor, other)
    } else {
        (other, raised_floor)
    };
    if !segment_clear(
        snapshot,
        raised.id,
        from.xz(),
        to.xz(),
        ground,
        ground,
        agent,
    ) {
        return None;
    }
    let points = space(&[from, to], agent.waypoint_spacing)?;
    let mut supports = Vec::with_capacity(points.len());
    for &point in &points {
        let support = world.support(point)?;
        if (support.top - ground).abs() > EPS {
            return None;
        }
        supports.push(Some(support));
    }
    let mut cost = 0.0f32;
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let length = a.distance(b);
        if length <= EPS {
            continue;
        }
        let steps = ((length / 0.5).ceil() as usize).clamp(1, 256);
        for i in 0..steps {
            let t = (i as f32 + 0.5) / steps as f32;
            let p = a.lerp_monotonic(b, t);
            let inside = p.x >= raised.lo.x
                && p.x <= raised.hi.x
                && p.z >= raised.lo.z
                && p.z <= raised.hi.z;
            let weight = if inside {
                top_cost
            } else {
                world.cost(Vec3::new(p.x, ground, p.z))
            };
            if !weight.is_finite() {
                return None;
            }
            cost += length / steps as f32 * weight;
        }
    }
    if !cost.is_finite() {
        return None;
    }
    let actions = vec![Action::Walk; points.len()];
    Some(Route {
        points,
        supports,
        actions,
        cost,
    })
}

pub(super) fn find_route(
    snapshot: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    world: &Geometry,
    raised: &Raised,
    agent: &Agent,
) -> Option<Route> {
    if !agent.radius.is_finite() || agent.radius <= 0.0 {
        return None;
    }
    let material = snapshot.part_material(raised.id);
    let top_cost = snapshot.part_rate(raised.id, agent);
    if !top_cost.is_finite() {
        return None;
    }
    let top = raised.top;
    if !top.is_finite() || top <= ground {
        return None;
    }
    let height = top - ground;
    if height < STEP_LIMIT - EPS {
        if raised.side.is_some() {
            return None;
        }
        return low_route(
            snapshot, start, finish, ground, world, raised, top_cost, agent,
        );
    }
    if !agent.can_jump || (!raised.start_on_top && height > JUMP_LIMIT + EPS) {
        return None;
    }
    let side = raised.side.as_ref();
    let ground_point = match side {
        Some(side) => side.anchor,
        None => {
            let point = if raised.start_on_top { finish } else { start };
            point.xz()
        }
    };
    let ground_floor = Vec3::new(ground_point.x, ground, ground_point.y);
    if !world.clear(ground_floor, ground_floor)
        || !world
            .support(ground_floor)
            .is_some_and(|support| (support.top - ground).abs() <= EPS)
    {
        return None;
    }
    let raised_top = Vec3::new(raised.point.x, top, raised.point.y);
    let p = raised.point;
    let depth = (p.x - raised.lo.x)
        .min(raised.hi.x - p.x)
        .min(p.y - raised.lo.z)
        .min(raised.hi.z - p.y);
    if !depth.is_finite() || depth <= EPS {
        return None;
    }
    let shallow = depth < agent.radius - EPS;
    let top_world = if shallow {
        None
    } else {
        let corners = [
            Vec3::new(raised.lo.x, top, raised.lo.z),
            Vec3::new(raised.lo.x, top, raised.hi.z),
            Vec3::new(raised.hi.x, top, raised.lo.z),
            Vec3::new(raised.hi.x, top, raised.hi.z),
            raised_top,
        ];
        let top_agent = Agent {
            radius: TAKEOFF_INSET,
            radius_explicit: agent.radius_explicit,
            height: agent.height,
            can_jump: agent.can_jump,
            waypoint_spacing: agent.waypoint_spacing,
            costs: agent.costs.clone(),
        };
        let geometry = Geometry::read_snapshot(snapshot, &corners, &top_agent, SEARCH_RADIUS);
        if !geometry.clear(raised_top, raised_top) {
            return None;
        }
        let support = geometry.support(raised_top)?;
        if (support.top - top).abs() > EPS {
            return None;
        }
        Some(geometry)
    };
    let mut best: Option<Route> = None;
    let side_face_index = match side {
        Some(side) => Some(side_face(raised, side)?),
        None => None,
    };
    for face in FACES {
        let side_face = side_face_index == Some(face);
        let along = match side {
            Some(side) if side_face => side.point,
            _ => raised.point,
        };
        let takeoff2 = if shallow {
            None
        } else {
            let Some(point) = takeoff_point(raised, face, along, side_face, agent) else {
                continue;
            };
            Some(point)
        };
        let face2 = match side {
            Some(side) if side_face => side.point,
            _ => face_point(raised, face),
        };
        let landing2 = match takeoff2 {
            Some(takeoff2) => {
                let Some(point) = landing_point(raised, face, takeoff2, agent) else {
                    continue;
                };
                point
            }
            None => face2 + outward(face) * (agent.radius + JUMP_MARGIN),
        };
        let landing = Vec3::new(landing2.x, ground, landing2.y);
        if !landing2.is_finite() || !world.clear(landing, landing) {
            continue;
        }
        let Some(mut ground_route) = (if raised.start_on_top {
            flat_route(world, landing, ground_floor, agent)
        } else {
            flat_route(world, ground_floor, landing, agent)
        }) else {
            continue;
        };
        if let Some(side) = side {
            if attach_side(&mut ground_route, side, ground, world, raised.start_on_top).is_none() {
                continue;
            }
            if hide_anchor(&mut ground_route, raised.start_on_top).is_none() {
                continue;
            }
            let (start, end) = if raised.start_on_top {
                let last = ground_route.points.len().saturating_sub(1);
                (last.saturating_sub(1), last)
            } else {
                (0, 1)
            };
            if space_segment(
                &mut ground_route,
                start,
                end,
                world,
                ground,
                agent.waypoint_spacing,
            )
            .is_none()
            {
                continue;
            }
        }
        let (top_route, jump_start2, extra_cost) = if shallow {
            let support = Support {
                top,
                material,
                shaped: None,
            };
            let top_route = Route {
                points: vec![raised_top, raised_top],
                supports: vec![Some(support), Some(support)],
                actions: vec![Action::Walk, Action::Walk],
                cost: 0.0,
            };
            let Some(gap) = jump_cost(world, ground, face2, landing2) else {
                continue;
            };
            let inside = p.distance(face2) * top_cost;
            if !inside.is_finite() || !gap.is_finite() {
                continue;
            }
            (top_route, p, inside + gap)
        } else {
            let Some(takeoff2) = takeoff2 else {
                continue;
            };
            let takeoff_top = Vec3::new(takeoff2.x, top, takeoff2.y);
            let geometry = top_world.as_ref()?;
            let top_route = if raised.start_on_top {
                flat_route(geometry, raised_top, takeoff_top, agent)
            } else {
                flat_route(geometry, takeoff_top, raised_top, agent)
            };
            let Some(top_route) = top_route else {
                continue;
            };
            if !top_route.supports.iter().all(std::option::Option::is_some) {
                continue;
            }
            if !top_route.points.windows(2).all(|pair| {
                segment_clear(
                    snapshot,
                    raised.id,
                    pair[0].xz(),
                    pair[1].xz(),
                    ground,
                    top,
                    agent,
                )
            }) {
                continue;
            }
            let Some(gap) = jump_cost(world, ground, face2, landing2) else {
                continue;
            };
            let inside = takeoff2.distance(face2) * top_cost;
            if !inside.is_finite() || !gap.is_finite() {
                continue;
            }
            (top_route, takeoff2, inside + gap)
        };
        if !segment_clear(
            snapshot,
            raised.id,
            jump_start2,
            landing2,
            ground,
            top,
            agent,
        ) {
            continue;
        }
        let Some(candidate) =
            build_candidate(top_route, ground_route, raised.start_on_top, extra_cost)
        else {
            continue;
        };
        if best
            .as_ref()
            .is_none_or(|current| candidate.cost + EPS < current.cost)
        {
            best = Some(candidate);
        }
    }
    best
}
