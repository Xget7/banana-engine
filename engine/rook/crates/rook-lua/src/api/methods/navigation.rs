//! PathfindingService and Path. Approximation: bounded horizontal A* over
//! part boxes, with Walk waypoints. No terrain, climbing, jumping, links
//! or modifiers. Material costs apply to supporting parts.

mod geometry;
mod search;

use std::collections::BTreeMap;

use glam::Vec3;
use mlua::{IntoLuaMulti, Lua, Value as LuaValue};
use rook_dom::{Change, Dom, InstanceId};
use rook_physics::Physics;
use rook_reflection::{PropertyId, database};
use rook_types::{Value, Vector3};
use rustc_hash::FxHashMap;

use self::geometry::Geometry;
use super::RawMethod;
use crate::api::instance::push_instance;
use crate::runtime::ctx::args::{Args, cast_name, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::scheduler::Queue;
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::{drain_deferred, fire};
use crate::runtime::world::{Job, WaitKind};
use crate::types::LPathWaypoint;

const SUCCESS: u32 = 0;
const NO_PATH: u32 = 5;
const WALK: u32 = 0;

#[derive(Debug)]
struct Agent {
    radius: f32,
    height: f32,
    waypoint_spacing: f32,
    costs: BTreeMap<String, f32>,
}

impl Default for Agent {
    fn default() -> Self {
        Self {
            radius: 2.0,
            height: 5.0,
            waypoint_spacing: 4.0,
            costs: BTreeMap::new(),
        }
    }
}

#[derive(Debug)]
struct PathState {
    agent: Agent,
    points: Vec<Vec3>,
    blocked: Vec<bool>,
    revision: u64,
}

struct Transition {
    path: InstanceId,
    revision: u64,
    name: &'static str,
    index: usize,
}

impl PathState {
    // Inference: an obstruction between two waypoints belongs to the
    // destination of that segment. Publish transitions in waypoint order.
    fn refresh(
        &mut self,
        id: InstanceId,
        dom: &mut Dom,
        physics: &mut Physics,
        events: &mut Vec<Transition>,
    ) {
        if self.points.is_empty() {
            return;
        }
        let world = Geometry::read(dom, physics, &self.points, &self.agent, 0.0);
        for (i, &p) in self.points.iter().enumerate() {
            let blocked = !world.clear(self.points[i.saturating_sub(1)], p);
            if blocked != self.blocked[i] {
                self.blocked[i] = blocked;
                events.push(Transition {
                    path: id,
                    revision: self.revision,
                    name: if blocked { "Blocked" } else { "Unblocked" },
                    index: i + 1,
                });
            }
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Navigation {
    paths: FxHashMap<InstanceId, PathState>,
    checked: u64,
    dirty: bool,
}

impl Navigation {
    fn insert(&mut self, path: InstanceId, agent: Agent) {
        self.paths.insert(
            path,
            PathState {
                agent,
                points: Vec::new(),
                blocked: Vec::new(),
                revision: 0,
            },
        );
    }

    pub(crate) fn ids(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.paths.keys().copied()
    }

    pub(crate) fn forget(&mut self, path: InstanceId) {
        self.paths.remove(&path);
    }

    // Also called at trim so changes after the last task step survive it.
    pub(crate) fn note_changes(&mut self, dom: &Dom) {
        let end = dom.journal().end();
        if !self.paths.is_empty() && !self.dirty && self.checked < end {
            self.dirty = dom
                .journal()
                .since(self.checked)
                .iter()
                .any(|change| match change {
                    Change::Property { id, property } => {
                        match dom.database().property(*property).name {
                            "CFrame" | "Size" | "size" | "Shape" | "shape" | "CanCollide"
                            | "Material" | "CollisionGroup" => dom.is_a(*id, "BasePart"),
                            "CollisionGroupData" => true,
                            _ => false,
                        }
                    }
                    Change::Reparented { subtree, .. } => {
                        subtree.iter().any(|&id| dom.is_a(id, "BasePart"))
                    }
                    _ => false,
                });
        }
        self.checked = end;
    }
}

/// Once per task step, after physics and Heartbeat. Release the world
/// borrow before a script can move a part, destroy a path or recompute it.
pub(crate) fn step(lua: &Lua) {
    let mut events = Vec::new();
    with_world(lua, |w| {
        w.navigation.note_changes(&w.dom);
        if !std::mem::take(&mut w.navigation.dirty) {
            return;
        }
        for (&id, state) in &mut w.navigation.paths {
            if !w.dom.is_destroyed(id)
                && (w.signals.has_connections(&SignalKey::event(id, "Blocked"))
                    || w.signals
                        .has_connections(&SignalKey::event(id, "Unblocked")))
            {
                state.refresh(id, &mut w.dom, &mut w.physics, &mut events);
            }
        }
    });
    if !events.is_empty() {
        events.sort_unstable_by_key(|event| (event.path, event.index));
        fire_transitions(lua, events);
        drain_deferred(lua);
    }
}

fn fire_transitions(lua: &Lua, events: Vec<Transition>) {
    for event in events {
        // An immediate handler may have replaced the rest of this route.
        if with_world(lua, |w| {
            w.navigation
                .paths
                .get(&event.path)
                .is_some_and(|path| path.revision == event.revision)
                && !w.dom.is_destroyed(event.path)
        }) {
            fire(
                lua,
                &SignalKey::event(event.path, event.name),
                &[LuaValue::Integer(event.index as mlua::Integer)],
            );
        }
    }
}

/// The `Path.Status` property.
fn status_prop() -> PropertyId {
    static PROP: std::sync::LazyLock<PropertyId> = std::sync::LazyLock::new(|| {
        let path = database().class_by_name("Path").expect("Path class").id;
        database()
            .find_canonical_property(path, "Status")
            .expect("Path.Status")
            .id
    });
    *PROP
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

/// `CreatePath(agentParameters?)`: a new Path with the given agent.
fn create_path(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let agent = agent_of(a)?;
    let id = new_path(lua, agent)?;
    Outcome::ret(lua, push_instance(lua, id)?)
}

fn new_path(lua: &Lua, agent: Agent) -> ApiResult<InstanceId> {
    super::mutate(lua, |w| {
        let id = w.dom.create_by_name("Path")?;
        w.dom
            .set_property(id, status_prop(), Value::Enum(NO_PATH))?;
        w.navigation.insert(id, agent);
        Ok(id)
    })
}

// The calls yield as documented. Computation is local and synchronous,
// with delivery at the next task step (timing inferred).
fn complete(lua: &Lua, result: impl IntoLuaMulti) -> ApiResult<Outcome> {
    let job = Job::Resume {
        thread: lua.current_thread(),
        args: result.into_lua_multi(lua)?.into_vec(),
        wait: WaitKind::None,
        epoch: None,
    };
    with_world(lua, |w| w.scheduler.schedule(Queue::Task, 0.0, job));
    Ok(Outcome::Yield)
}

// The legacy grid and smoothing algorithms are unavailable. Apply the
// documented raw-path input bound and use the same search for both.
fn legacy_path_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let max_distance = a.number(2)?;
    if max_distance > 512.0 {
        return Err(ScriptError("MaxDistance is too large".into()));
    }
    if !max_distance.is_finite() || max_distance < 0.0 {
        return Err(ScriptError("Invalid MaxDistance".into()));
    }
    find_path_async(lua, this, a)
}

fn find_path_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (start, finish) = endpoints(a)?;
    let id = new_path(lua, Agent::default())?;
    compute(lua, id, start, finish)?;
    complete(lua, push_instance(lua, id)?)
}

fn compute_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (start, finish) = endpoints(a)?;
    compute(lua, this, start, finish)?;
    complete(lua, ())
}

fn endpoints(a: &Args) -> ApiResult<(Vec3, Vec3)> {
    let (start, finish) = (a.vector3(0)?.0, a.vector3(1)?.0);
    if !start.is_finite() || !finish.is_finite() {
        return Err(ScriptError("Path endpoints must be finite".into()));
    }
    Ok((start, finish))
}

fn compute(lua: &Lua, id: InstanceId, start: Vec3, finish: Vec3) -> ApiResult<()> {
    super::mutate(lua, |w| {
        let Some(state) = w.navigation.paths.get_mut(&id) else {
            return Ok(());
        };
        state.revision += 1;
        state.points = search::find_path(&mut w.dom, &mut w.physics, start, finish, &state.agent)
            .unwrap_or_default();
        state.blocked = vec![false; state.points.len()];
        let status = if state.points.is_empty() {
            NO_PATH
        } else {
            SUCCESS
        };
        w.dom.set_property(id, status_prop(), Value::Enum(status))?;
        Ok(())
    })
}

fn points(lua: &Lua, id: InstanceId) -> Vec<Vec3> {
    with_world(lua, |w| {
        w.navigation
            .paths
            .get(&id)
            .map(|s| s.points.clone())
            .unwrap_or_default()
    })
}

fn get_waypoints(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let table = lua.create_sequence_from(points(lua, this).into_iter().map(|p| LPathWaypoint {
        position: Vector3(p),
        action: WALK,
        label: String::new(),
    }))?;
    Outcome::ret(lua, table)
}

fn get_point_coordinates(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let table = lua.create_sequence_from(
        points(lua, this)
            .into_iter()
            .map(|p| crate::runtime::ctx::convert::vector3_to_lua(Vector3(p))),
    )?;
    Outcome::ret(lua, table)
}

fn check_occlusion_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let start = a.number(0)?;
    let mut events = Vec::new();
    let answer = with_world(lua, |w| {
        let Some(state) = w.navigation.paths.get_mut(&this) else {
            return Ok(-1);
        };
        if !start.is_finite() || start < 0.0 || start > state.points.len() as f64 {
            return Err(ScriptError(
                "The start index must be between 0 and the number of waypoints.".into(),
            ));
        }
        state.refresh(this, &mut w.dom, &mut w.physics, &mut events);
        let from = (start as usize).saturating_sub(1);
        Ok(state
            .blocked
            .iter()
            .enumerate()
            .skip(from)
            .find(|&(_, &blocked)| blocked)
            .map_or(-1, |(i, _)| (i + 1) as i32))
    })?;
    fire_transitions(lua, events);
    complete(lua, answer)
}

fn positive(value: &LuaValue, name: &str, allow_infinite: bool) -> ApiResult<f32> {
    let n = number_of(value).unwrap_or(f64::NAN);
    let f = n as f32;
    if f > 0.0 && (f.is_finite() || (allow_infinite && n == f64::INFINITY)) {
        return Ok(f);
    }
    Err(ScriptError(format!("Invalid pathfinding {name}")))
}

fn agent_of(a: &Args) -> ApiResult<Agent> {
    let mut agent = Agent::default();
    let LuaValue::Table(t) = a.get(0) else {
        if matches!(a.get(0), LuaValue::Nil) {
            return Ok(agent);
        }
        return Err(ScriptError(format!(
            "Unable to cast {} to Dictionary",
            cast_name(a.get(0))
        )));
    };
    for pair in t.pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair?;
        let LuaValue::String(key) = key else { continue };
        match key.to_string_lossy().as_ref() {
            "AgentRadius" => agent.radius = positive(&value, "AgentRadius", false)?,
            "AgentHeight" => agent.height = positive(&value, "AgentHeight", false)?,
            "WaypointSpacing" => {
                agent.waypoint_spacing = positive(&value, "WaypointSpacing", true)?
            }
            "Costs" => {
                if let LuaValue::Table(costs) = value {
                    for cost in costs.pairs::<LuaValue, LuaValue>() {
                        let (material, weight) = cost?;
                        if let LuaValue::String(material) = material {
                            agent.costs.insert(
                                material.to_string_lossy(),
                                positive(&weight, "cost", true)?,
                            );
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(agent)
}
