use glam::{Vec2, Vec3, Vec3Swizzles};
use rook_dom::{Dom, InstanceId};
use rook_physics::{Filter, Physics, Region, part_box};
use rook_types::CFrame;

use super::super::geometry::{Geometry, STEP, Support};
use super::super::{Agent, WALK, jump_action};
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
    let actions = vec![WALK; points.len()];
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
        route.actions.push(WALK);
    } else {
        route.points.insert(0, point);
        route.supports.insert(0, Some(support));
        route.actions.insert(0, WALK);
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

#[expect(clippy::too_many_arguments)]
fn segment_clear(
    dom: &mut Dom,
    physics: &mut Physics,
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
    let region = Region::Box {
        cframe: CFrame::from_position(center),
        size,
    };
    let filter = Filter {
        respect_can_collide: true,
        ..Filter::default()
    };
    let parts = physics.parts_in_bounds(dom, region, &filter, 0);
    for part in parts {
        if part == own {
            continue;
        }
        let Some((lo, hi)) = part_box(dom, part) else {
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
    let jump = jump_action();
    if start_on_top {
        let mut points = top_route.points;
        let mut supports = top_route.supports;
        let mut actions = top_route.actions;
        let jump_index = points.len();
        points.extend(ground_route.points);
        supports.extend(ground_route.supports);
        if actions.len() < points.len() {
            actions.resize(points.len(), WALK);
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
            actions.resize(points.len(), WALK);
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
    dom: &mut Dom,
    physics: &mut Physics,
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
        dom,
        physics,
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
            let p = a.lerp(b, t);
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
    let actions = vec![WALK; points.len()];
    Some(Route {
        points,
        supports,
        actions,
        cost,
    })
}

#[expect(clippy::too_many_arguments)]
pub(super) fn find_route(
    dom: &mut Dom,
    physics: &mut Physics,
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
    let material = dom
        .enum_item_property(raised.id, "Material")
        .unwrap_or("Plastic");
    let top_cost = agent.costs.get(material).copied().unwrap_or(1.0);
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
            dom, physics, start, finish, ground, world, raised, top_cost, agent,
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
        let geometry = Geometry::read(dom, physics, &corners, &top_agent, SEARCH_RADIUS);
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
            flat_route(world, landing, ground_floor, None, agent)
        } else {
            flat_route(world, ground_floor, landing, None, agent)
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
            let support = Support { top, material };
            let top_route = Route {
                points: vec![raised_top, raised_top],
                supports: vec![Some(support), Some(support)],
                actions: vec![WALK, WALK],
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
                flat_route(geometry, raised_top, takeoff_top, None, agent)
            } else {
                flat_route(geometry, takeoff_top, raised_top, None, agent)
            };
            let Some(top_route) = top_route else {
                continue;
            };
            if !top_route.supports.iter().all(std::option::Option::is_some) {
                continue;
            }
            if !top_route.points.windows(2).all(|pair| {
                segment_clear(
                    dom,
                    physics,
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
            dom,
            physics,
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

#[cfg(test)]
mod tests {
    use crate::Runtime;
    use crate::runtime::scheduler::{Clock, Queue};
    use rook_dom::Dom;

    const PRELUDE: &str = r#"
local service = game:GetService("PathfindingService")
local floorTop = 2000.25
local queryY = floorTop + 0.25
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
local function near(a, b)
    return math.abs(a - b) <= 0.002
end
local function rect_distance(p, x0, x1, z0, z1)
    local dx = math.max(x0 - p.X, 0, p.X - x1)
    local dz = math.max(z0 - p.Z, 0, p.Z - z1)
    return math.sqrt(dx * dx + dz * dz)
end
local function assert_waypoint(wp, x, y, z)
    local p = wp.Position
    assert(near(p.X, x) and near(p.Y, y) and near(p.Z, z), tostring(p))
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

    fn scene(script: &str, frames: u32) {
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
        let out = rt
            .take_log()
            .into_iter()
            .map(|e| match e.kind {
                crate::runtime::world::MessageType::Error => format!("ERR {}", e.message),
                _ => e.message,
            })
            .collect::<Vec<_>>();
        assert_eq!(out, ["done"], "\nscript:\n{script}");
    }

    #[test]
    fn mixed_top_route_drops_from_the_shared_block_with_clearance() {
        scene(
            r#"
        floor()
        local x0, x1, z0, z1 = 148, 172, 148, 172
        box(160, floorTop + 4, 160, 24, 8, 24)
        local startPoint = Vector3.new(160, queryY, 160)
        local finishPoint = Vector3.new(171, queryY, 160)
        for _, radius in ipairs({1, 2, 4}) do
            local path = service:CreatePath({AgentRadius = radius})
            path:ComputeAsync(startPoint, finishPoint)
            assert(path.Status == Enum.PathStatus.Success, "radius " .. radius)
            local points = path:GetWaypoints()
            assert(#points >= 4, "count " .. #points)
            assert_waypoint(points[1], 160, 2009, 160)
            assert_waypoint(points[#points], 172, 2001, 160)
            assert(points[1].Action == Enum.PathWaypointAction.Walk)
            assert(points[#points].Action == Enum.PathWaypointAction.Walk)
            local jumps = 0
            for i = 2, #points - 1 do
                local wp = points[i]
                local p = wp.Position
                assert(wp.Action == Enum.PathWaypointAction.Walk or wp.Action == Enum.PathWaypointAction.Jump)
                if wp.Action == Enum.PathWaypointAction.Jump then
                    assert(wp.Label == "Jump")
                    jumps = jumps + 1
                else
                    assert(wp.Label == "Plastic", i .. " " .. wp.Label)
                end
                assert(near(p.Y, 2009) or near(p.Y, 2001), i .. " y=" .. p.Y)
                if near(p.Y, 2009) then
                    assert(p.X >= x0 + 1 - 0.002 and p.X <= x1 - 1 + 0.002, i .. " top x=" .. p.X)
                    assert(p.Z >= z0 + radius - 0.002 and p.Z <= z1 - radius + 0.002, i .. " top z=" .. p.Z)
                elseif wp.Action == Enum.PathWaypointAction.Jump then
                    assert(rect_distance(p, x0, x1, z0, z1) >= radius - 0.002, i .. " landing clearance")
                else
                    assert(rect_distance(p, x0, x1, z0, z1) >= 0.002, i .. " projected approach inside")
                end
                local a = points[i - 1].Position
                local b = p
                if i > 2 then
                    local d = (b - a).Magnitude
                    assert(d <= 4.002 or wp.Action == Enum.PathWaypointAction.Jump, i .. " spacing " .. d)
                end
            end
            assert(jumps == 1, "jumps " .. jumps)
            no_path(path, finishPoint, startPoint)
        end
    "#,
            180,
        );
    }

    #[test]
    fn mixed_top_matches_recorded_studio_waypoint_geometry() {
        scene(
            r#"
        floor()
        box(160, floorTop + 4, 160, 24, 8, 24)
        local startPoint = Vector3.new(160, queryY, 160)
        local path = service:CreatePath({AgentRadius = 2})
        local cases = {
            {"out-149-156", 149, 156, 149, 157.5, 145, 157.5, 148, 156},
            {"out-149-159.5", 149, 159.5, 149, 159.5, 145, 159.5, 148, 159.5},
            {"out-149-160", 149, 160, 149, 160.5, 145, 160.5, 148, 160},
            {"out-149-160.5", 149, 160.5, 149, 160.5, 145, 160.5, 148, 160.5},
            {"out-149-164", 149, 164, 149, 162.5, 145, 162.5, 148, 164},
            {"out-171-156", 171, 156, 171, 157.5, 175, 157.5, 172, 156},
            {"out-171-159.5", 171, 159.5, 171, 159.5, 175, 159.5, 172, 159.5},
            {"out-171-160", 171, 160, 171, 159.5, 175, 159.5, 172, 160},
            {"out-171-160.5", 171, 160.5, 171, 160.5, 175, 160.5, 172, 160.5},
            {"out-171-164", 171, 164, 171, 162.5, 175, 162.5, 172, 164},
        }
        for _, case in ipairs(cases) do
            local id = case[1]
            local finishPoint = Vector3.new(case[2], queryY, case[3])
            path:ComputeAsync(startPoint, finishPoint)
            assert(path.Status == Enum.PathStatus.Success, id .. " status")
            local points = path:GetWaypoints()
            assert(#points == 6, id .. " count " .. #points)
            assert_waypoint(points[1], 160, 2009, 160)
            assert_waypoint(points[4], case[4], 2009, case[5])
            assert_waypoint(points[5], case[6], 2001, case[7])
            assert_waypoint(points[6], case[8], 2001, case[9])
            assert(points[1].Action == Enum.PathWaypointAction.Walk and points[1].Label == "Plastic")
            assert(points[4].Action == Enum.PathWaypointAction.Walk and points[4].Label == "Plastic")
            assert(points[5].Action == Enum.PathWaypointAction.Jump and points[5].Label == "Jump")
            assert(points[6].Action == Enum.PathWaypointAction.Walk and points[6].Label == "Plastic")
            for i = 1, 4 do
                assert(points[i].Position.Y == 2009, id .. " top y " .. i)
            end
            for i = 2, 4 do
                local a, b = points[i - 1].Position, points[i].Position
                assert((b - a).Magnitude <= 4.002, id .. " spacing " .. i)
            end
            no_path(path, finishPoint, startPoint)
        end
        local casesExact = {
            {"out-149-156", 149, 156, {
                {160, 2009, 160},
                {156.09947204589844, 2009, 159.11351013183594},
                {152.19894409179688, 2009, 158.22703552246094},
                {149, 2009, 157.5},
                {145, 2001, 157.5},
                {148, 2001, 156},
            }},
            {"mixed-top", 171, 160, {
                {160, 2009, 160},
                {163.99588012695312, 2009, 159.81837463378906},
                {167.99176025390625, 2009, 159.63673400878906},
                {171, 2009, 159.5},
                {175, 2001, 159.5},
                {172, 2001, 160},
            }},
        }
        for _, case in ipairs(casesExact) do
            path:ComputeAsync(startPoint, Vector3.new(case[2], queryY, case[3]))
            assert(path.Status == Enum.PathStatus.Success, case[1] .. " status")
            local points = path:GetWaypoints()
            assert(#points == #case[4], case[1] .. " count " .. #points)
            for i, expected in ipairs(case[4]) do
                assert_waypoint(points[i], expected[1], expected[2], expected[3])
            end
        end
    "#,
            180,
        );
    }

    #[test]
    fn mixed_top_takeoff_and_projected_landing_follow_measured_radii() {
        scene(
            r#"
        floor()
        box(160, floorTop + 4, 160, 24, 8, 24)
        local startPoint = Vector3.new(160, queryY, 160)
        for _, radius in ipairs({1, 2, 3, 4}) do
            for _, item in ipairs({
                {149, 160.5, 147 - radius, 160, 149, 160.5},
                {171, 159.5, 173 + radius, -160, 171, 159.5},
            }) do
                local finishX, lateral, landingX, sideSign, takeoffX, takeoffZ = item[1], item[2], item[3], item[4], item[5], item[6]
                local finishPoint = Vector3.new(finishX, queryY, 160)
                local path = service:CreatePath({AgentRadius = radius})
                path:ComputeAsync(startPoint, finishPoint)
                assert(path.Status == Enum.PathStatus.Success, radius .. " " .. finishX .. " status")
                local points = path:GetWaypoints()
                local extra = radius >= 3 and 1 or 0
                assert(#points == 6 + extra, radius .. " " .. finishX .. " count " .. #points)
                assert_waypoint(points[1], 160, 2009, 160)
                if finishX == 149 then
                    assert_waypoint(points[2], 156.00411987304688, 2009, 160.18162536621094)
                    assert_waypoint(points[3], 152.00823974609375, 2009, 160.36326599121094)
                else
                    assert_waypoint(points[2], 163.99588012695312, 2009, 159.81837463378906)
                    assert_waypoint(points[3], 167.99176025390625, 2009, 159.63673400878906)
                end
                assert_waypoint(points[4], takeoffX, 2009, takeoffZ)
                assert_waypoint(points[5], landingX, 2001, takeoffZ)
                assert(points[4].Action == Enum.PathWaypointAction.Walk and points[4].Label == "Plastic")
                assert(points[5].Action == Enum.PathWaypointAction.Jump and points[5].Label == "Jump")
                if extra == 1 then
                    local expected = {
                        [3] = {147.9691162109375, 160.0038604736328, 172.0308837890625, 159.9961395263672},
                        [4] = {146.9801483154297, 160.10198974609375, 173.0198516845703, 159.89801025390625},
                    }
                    local row = expected[radius]
                    local x, z = finishX == 149 and row[1] or row[3], finishX == 149 and row[2] or row[4]
                    assert_waypoint(points[6], x, 2001, z)
                    assert(points[6].Action == Enum.PathWaypointAction.Walk and points[6].Label == "Plastic")
                end
                assert_waypoint(points[#points], finishX == 149 and 148 or 172, 2001, 160)
                assert(points[#points].Action == Enum.PathWaypointAction.Walk and points[#points].Label == "Plastic")
                no_path(path, finishPoint, startPoint)
                local walk = service:CreatePath({AgentRadius = radius, AgentCanJump = false})
                no_path(walk, startPoint, finishPoint)
                no_path(walk, finishPoint, startPoint)
            end
        end
    "#,
            320,
        );
    }

    #[test]
    fn mixed_top_spacing_and_z_axis_match_recorded_controls() {
        scene(
            r#"
        floor()
        box(160, floorTop + 4, 160, 24, 8, 24)
        local startPoint = Vector3.new(160, queryY, 160)
        local counts = {
            ["x-1-2"]=10, ["z-1-2"]=10, ["x-2-2"]=10, ["z-2-2"]=10,
            ["x-4-2"]=11, ["z-4-2"]=11, ["x-1-3"]=7, ["z-1-3"]=7,
            ["x-2-3"]=8, ["z-2-3"]=8, ["x-4-3"]=8, ["z-4-3"]=8,
            ["x-1-4"]=6, ["z-1-4"]=6, ["x-2-4"]=6, ["z-2-4"]=6,
            ["x-4-4"]=7, ["z-4-4"]=7, ["x-1-6"]=5, ["z-1-6"]=5,
            ["x-2-6"]=5, ["z-2-6"]=5, ["x-4-6"]=5, ["z-4-6"]=5,
        }
        for _, spacing in ipairs({2, 3, 4, 6}) do
            for _, radius in ipairs({1, 2, 4}) do
                for _, axis in ipairs({"x", "z"}) do
                    local id = axis .. "-" .. radius .. "-" .. spacing
                    local finishPoint = axis == "x" and Vector3.new(171, queryY, 160)
                        or Vector3.new(160, queryY, 171)
                    local path = service:CreatePath({AgentRadius = radius, WaypointSpacing = spacing})
                    path:ComputeAsync(startPoint, finishPoint)
                    assert(path.Status == Enum.PathStatus.Success, id .. " status")
                    local points = path:GetWaypoints()
                    assert(#points == counts[id], id .. " count " .. #points)
                    local jumpIndex = nil
                    for i, wp in ipairs(points) do
                        if wp.Action == Enum.PathWaypointAction.Jump then
                            assert(jumpIndex == nil, id .. " duplicate jump")
                            jumpIndex = i
                        end
                    end
                    assert(jumpIndex ~= nil, id .. " jump")
                    local takeoff = points[jumpIndex - 1].Position
                    local landing = points[jumpIndex].Position
                    local finish = points[#points].Position
                    if axis == "x" then
                        assert_waypoint(points[jumpIndex - 1], 171, 2009, 159.5)
                        assert_waypoint(points[jumpIndex], 173 + radius, 2001, 159.5)
                        assert_waypoint(points[#points], 172, 2001, 160)
                        landing = points[jumpIndex].Position
                    else
                        assert_waypoint(points[jumpIndex - 1], 160.5, 2009, 171)
                        assert_waypoint(points[jumpIndex], 160.5, 2001, 173 + radius)
                        assert_waypoint(points[#points], 160, 2001, 172)
                    end
                    for i = 2, jumpIndex - 1 do
                        local a, b = points[i - 1].Position, points[i].Position
                        assert((b - a).Magnitude <= spacing + 0.002, id .. " top spacing " .. i)
                    end
                    for i = jumpIndex + 2, #points do
                        local a, b = points[i - 1].Position, points[i].Position
                        assert((b - a).Magnitude <= spacing + 0.002, id .. " ground spacing " .. i)
                    end
                    assert(takeoff == points[jumpIndex - 1].Position and finish == points[#points].Position)
                end
            end
        end
        local exact = {
            {"x-1-2", 1, 2, Vector3.new(171, queryY, 160), {
                {160, 2009, 160},
                {161.99794006347656, 2009, 159.9091796875},
                {163.99588012695312, 2009, 159.818359375},
                {165.9938201904297, 2009, 159.72755432128906},
                {167.99176025390625, 2009, 159.63673400878906},
                {169.9897003173828, 2009, 159.54592895507812},
                {171, 2009, 159.5},
                {174, 2001, 159.5},
                {172.05970764160156, 2001, 159.98507690429688},
                {172, 2001, 160},
            }},
            {"z-4-2", 4, 2, Vector3.new(160, queryY, 171), {
                {160, 2009, 160},
                {160.0908203125, 2009, 161.99794006347656},
                {160.181640625, 2009, 163.99588012695312},
                {160.27244567871094, 2009, 165.9938201904297},
                {160.36326599121094, 2009, 167.99176025390625},
                {160.45407104492188, 2009, 169.9897003173828},
                {160.5, 2009, 171},
                {160.5, 2001, 177},
                {160.30099487304688, 2001, 175.00991821289062},
                {160.10198974609375, 2001, 173.01983642578125},
                {160, 2001, 172},
            }},
        }
        for _, case in ipairs(exact) do
            local path = service:CreatePath({AgentRadius = case[2], WaypointSpacing = case[3]})
            path:ComputeAsync(startPoint, case[4])
            assert(path.Status == Enum.PathStatus.Success, case[1] .. " status")
            local points = path:GetWaypoints()
            assert(#points == #case[5], case[1] .. " count " .. #points)
            for i, expected in ipairs(case[5]) do
                assert_waypoint(points[i], expected[1], expected[2], expected[3])
            end
        end
    "#,
            180,
        );
    }

    #[test]
    fn mixed_top_requires_a_jump_and_a_clear_side_approach() {
        scene(
            r#"
        floor()
        local block = box(160, floorTop + 4, 160, 24, 8, 24)
        local startPoint = Vector3.new(160, queryY, 160)
        local finishPoint = Vector3.new(171, queryY, 160)
        local still = service:CreatePath({AgentRadius = 2, AgentCanJump = false})
        no_path(still, startPoint, finishPoint)
        local approach = box(174, floorTop + 4, 160, 2, 8, 8)
        local path = service:CreatePath({AgentRadius = 2})
        no_path(path, startPoint, finishPoint)
        approach:Destroy()
        task.wait(0.25)
        path:ComputeAsync(startPoint, finishPoint)
        assert(path.Status == Enum.PathStatus.Success)
        block.Material = Enum.Material.Wood
        local closed = service:CreatePath({AgentRadius = 2, Costs = {Wood = math.huge}})
        no_path(closed, startPoint, finishPoint)
    "#,
            180,
        );
    }
}
