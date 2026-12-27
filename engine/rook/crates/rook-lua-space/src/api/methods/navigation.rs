use glam::Vec3;
use mlua::{IntoLuaMulti, Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_navigation::{Agent, Ticket, Transition};
use rook_types::Vector3;

use super::RawMethod;
use crate::api::instance::push_instance;
use crate::runtime::ctx::args::{Args, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::scheduler::Queue;
use crate::runtime::signal::{SignalKey, Signals};
use crate::runtime::threads::{drain_deferred, fire};
use crate::runtime::world::{Handler, Job, WaitKind, World};
use crate::space_area::SPACE;
use crate::types::LPathWaypoint;

/// Once per task step, after physics and Heartbeat. Release the world
/// borrow before a script can move a part, destroy a path or recompute it.
pub(crate) fn step(lua: &Lua) {
    let events = with_world(lua, |w| {
        let now = w.scheduler.now();
        let World {
            area,
            dom,
            physics,
            signals,
            ..
        } = w;
        let navigation = &mut area[SPACE].navigation;
        let mut events = navigation.step(dom, physics, now, |path| observed(signals, path));
        let (prepared, answered) = navigation.advance(dom, physics, |path| observed(signals, path));
        events.extend(prepared);
        for job in answered
            .into_iter()
            .filter_map(|ticket| w.area[SPACE].navigation_waiting.remove(&ticket))
        {
            w.scheduler.schedule(Queue::Task, 0.0, job);
        }
        events
    });
    deliver(lua, events);
}

fn observed(signals: &Signals<Handler>, path: InstanceId) -> bool {
    ["Blocked", "Unblocked"]
        .into_iter()
        .any(|event| signals.has_connections(&SignalKey::event(path, event)))
}

fn deliver(lua: &Lua, events: Vec<Transition>) {
    if events.is_empty() {
        return;
    }
    for event in events {
        // An immediate handler may have replaced the rest of this route.
        if with_world(lua, |w| w.area[SPACE].navigation.is_current(&w.dom, &event)) {
            fire(
                lua,
                &SignalKey::event(event.path, event.name),
                &[LuaValue::Integer(event.index as mlua::Integer)],
            );
        }
    }
    drain_deferred(lua);
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("PathfindingService", "CreatePath") => create_path,
        ("PathfindingService", "FindPathAsync") => find_path_async,
        ("PathfindingService", "ComputeRawPathAsync" | "ComputeSmoothPathAsync") => {
            legacy_path_async
        }
        ("Path", "ComputeAsync") => compute_async,
        ("Path", "GetWaypoints") => get_waypoints,
        ("Path", "GetPointCoordinates") => get_point_coordinates,
        ("Path", "CheckOcclusionAsync") => check_occlusion_async,
        _ => return None,
    })
}

const SMALLEST_SPACING: f32 = 0.1;

fn radius(value: &LuaValue) -> ApiResult<f32> {
    match number_of(value) {
        Some(0.0) => Ok(0.0),
        None => Err(cast_error(value, "float")),
        Some(_) => positive(value, "AgentRadius", false),
    }
}

fn spacing(value: &LuaValue) -> ApiResult<f32> {
    match number_of(value) {
        Some(n) if n <= 0.0 && n.is_finite() => Ok(SMALLEST_SPACING),
        _ => positive(value, "WaypointSpacing", true),
    }
}

/// `CreatePath(agentParameters?)`: a new Path with the given agent.
fn create_path(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let agent = agent_of(a)?;
    let id = new_path(lua, agent)?;
    Outcome::ret(lua, push_instance(lua, id)?)
}

fn new_path(lua: &Lua, agent: Agent) -> ApiResult<InstanceId> {
    super::mutate(lua, |w| w.area[SPACE].navigation.create(&mut w.dom, agent))
}

fn complete(lua: &Lua, waiting: Option<Ticket>, result: impl IntoLuaMulti) -> ApiResult<Outcome> {
    let job = Job::Resume {
        thread: lua.current_thread(),
        args: result.into_lua_multi(lua)?.into_vec(),
        wait: WaitKind::None,
        epoch: None,
    };
    with_world(lua, |w| match waiting {
        Some(ticket) => {
            w.area[SPACE].navigation_waiting.insert(ticket, job);
        }
        None => {
            w.scheduler.schedule(Queue::Task, 0.0, job);
        }
    });
    Ok(Outcome::Yield)
}

// The legacy grid and smoothing algorithms are unavailable. Use the same
// search for both.
fn legacy_path_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (start, finish) = endpoints(a)?;
    number_of(a.get(2)).ok_or_else(|| a.cast_error(2, "float"))?;
    find_path(lua, start, finish)
}

fn find_path_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (start, finish) = endpoints(a)?;
    find_path(lua, start, finish)
}

fn find_path(lua: &Lua, start: Vec3, finish: Vec3) -> ApiResult<Outcome> {
    let id = new_path(lua, Agent::default())?;
    let waiting = compute(lua, id, start, finish)?;
    let path = push_instance(lua, id)?;
    complete(lua, waiting, path)
}

fn compute_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (start, finish) = endpoints(a)?;
    let waiting = compute(lua, this, start, finish)?;
    complete(lua, waiting, ())
}

fn endpoints(a: &Args) -> ApiResult<(Vec3, Vec3)> {
    let (start, finish) = (vector3_arg(a, 0)?, vector3_arg(a, 1)?);
    if !start.is_finite() || !finish.is_finite() {
        return Err(ScriptError("Path endpoints must be finite".into()));
    }
    Ok((start, finish))
}

fn vector3_arg(a: &Args, i: usize) -> ApiResult<Vec3> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        LuaValue::Vector(v) => Ok(crate::runtime::ctx::convert::from_lua_vector(*v).0),
        v => Err(cast_error(v, "Vector3")),
    }
}

fn compute(lua: &Lua, id: InstanceId, start: Vec3, finish: Vec3) -> ApiResult<Option<Ticket>> {
    let (events, waiting) = super::mutate(lua, |w| {
        let World {
            area,
            dom,
            physics,
            signals,
            ..
        } = w;
        let navigation = &mut area[SPACE].navigation;
        navigation.compute(id, start, finish, dom, physics, |path| {
            observed(signals, path)
        })
    })?;
    deliver(lua, events);
    Ok(waiting)
}

fn waypoint_data(lua: &Lua, id: InstanceId) -> Vec<LPathWaypoint> {
    with_world(lua, |w| {
        w.area[SPACE]
            .navigation
            .waypoints(id)
            .into_iter()
            .map(|waypoint| LPathWaypoint {
                position: Vector3(waypoint.position),
                action: waypoint.action,
                label: waypoint.label,
            })
            .collect()
    })
}

fn get_waypoints(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let table = lua.create_sequence_from(waypoint_data(lua, this))?;
    Outcome::ret(lua, table)
}

fn get_point_coordinates(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let table = lua.create_sequence_from(
        (waypoint_data(lua, this).into_iter())
            .map(|waypoint| crate::runtime::ctx::convert::vector3_to_lua(waypoint.position)),
    )?;
    Outcome::ret(lua, table)
}

fn check_occlusion_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let start = a.number(0)?;
    let blocked = with_world(lua, |w| w.area[SPACE].navigation.first_blocked(this, start))
        .map_err(|_| ScriptError("Start point value is invalid".into()))?;
    complete(lua, None, blocked.map_or(-1, |index| index as i32))
}

fn positive(value: &LuaValue, name: &str, allow_infinite: bool) -> ApiResult<f32> {
    let n = number_of(value).unwrap_or(f64::NAN);
    let f = n as f32;
    if f > 0.0 && (f.is_finite() || (allow_infinite && n == f64::INFINITY)) {
        return Ok(f);
    }
    Err(ScriptError(format!("Invalid pathfinding {name}")))
}

fn dictionary(value: &LuaValue) -> ApiResult<mlua::Table> {
    match value {
        LuaValue::Table(t) => {
            if !t.raw_get::<LuaValue>(1)?.is_nil() {
                Err(ScriptError("Unable to cast Array to Dictionary".into()))
            } else {
                Ok(t.clone())
            }
        }
        v => Err(cast_error(v, "Dictionary")),
    }
}

fn agent_of(a: &Args) -> ApiResult<Agent> {
    let mut agent = Agent::default();
    let value = a.get(0);
    if value.is_nil() {
        return Ok(agent);
    }
    let t = dictionary(value)?;
    for pair in t.pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair?;
        let LuaValue::String(key) = key else { continue };
        match key.to_string_lossy().as_ref() {
            "AgentRadius" => {
                agent.radius = radius(&value)?;
                agent.radius_explicit = true;
            }
            "AgentHeight" => agent.height = positive(&value, "AgentHeight", false)?,
            "AgentCanJump" => match value {
                LuaValue::Boolean(can) => agent.can_jump = can,
                LuaValue::Nil => {}
                other => return Err(cast_error(&other, "bool")),
            },
            "WaypointSpacing" => agent.waypoint_spacing = spacing(&value)?,
            "Costs" if !value.is_nil() => {
                let costs = dictionary(&value)?;
                for cost in costs.pairs::<LuaValue, LuaValue>() {
                    let (material, weight) = cost?;
                    if let LuaValue::String(material) = material {
                        let material = material.to_string_lossy();
                        if number_of(&weight).is_none() {
                            return Err(ScriptError(format!(
                                "The cost for {material} should be a number."
                            )));
                        }
                        agent
                            .costs
                            .insert(material, positive(&weight, "cost", true)?);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(agent)
}
