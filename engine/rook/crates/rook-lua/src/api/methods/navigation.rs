//! PathfindingService and Path. Approximation: bounded horizontal A* over
//! part boxes, with Walk and bounded step or jump traversals. No terrain,
//! climbing, links or modifiers. Material costs apply to supporting parts.

mod geometry;
mod jump;
mod search;

use std::collections::BTreeMap;

use glam::Vec3;
use mlua::{IntoLuaMulti, Lua, Value as LuaValue};
use rook_dom::{Change, Dom, InstanceId};
use rook_physics::Physics;
use rook_reflection::{PropertyId, database};
use rook_types::{Value, Vector3};
use rustc_hash::FxHashMap;

use self::geometry::{Geometry, STEP, Support};
use super::RawMethod;
use crate::api::instance::push_instance;
use crate::runtime::ctx::args::{Args, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::scheduler::Queue;
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::{drain_deferred, fire};
use crate::runtime::world::{Job, WaitKind};
use crate::types::LPathWaypoint;

#[cfg(test)]
mod contact_tests;

const SUCCESS: u32 = 0;
const NO_PATH: u32 = 5;
pub(super) const WALK: u32 = 0;

fn jump_action() -> u32 {
    static VALUE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| {
        let action = database()
            .enum_by_name("PathWaypointAction")
            .expect("PathWaypointAction")
            .id;
        database().enum_info(action).item_value("Jump").unwrap_or(1)
    });
    *VALUE
}

#[derive(Debug)]
struct Agent {
    radius: f32,
    radius_explicit: bool,
    height: f32,
    can_jump: bool,
    waypoint_spacing: f32,
    costs: BTreeMap<String, f32>,
}

impl Default for Agent {
    fn default() -> Self {
        Self {
            radius: 2.0,
            radius_explicit: false,
            height: 5.0,
            can_jump: true,
            waypoint_spacing: 4.0,
            costs: BTreeMap::new(),
        }
    }
}

#[derive(Debug)]
struct PathState {
    agent: Agent,
    points: Vec<Vec3>,
    supports: Vec<Option<Support>>,
    actions: Vec<u32>,
    blocked: Vec<bool>,
    revision: u64,
    tracked: bool,
}

struct Transition {
    path: InstanceId,
    revision: u64,
    name: &'static str,
    index: usize,
}

#[derive(Clone, Copy)]
struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    fn around(points: &[Vec3], start: Vec3, finish: Vec3) -> Self {
        let mut min = start.min(finish);
        let mut max = start.max(finish);
        for &p in points {
            min = min.min(p);
            max = max.max(p);
        }
        Self { min, max }
    }

    fn overlaps(self, other: Self) -> bool {
        self.min.x <= other.max.x
            && other.min.x <= self.max.x
            && self.min.y <= other.max.y
            && other.min.y <= self.max.y
            && self.min.z <= other.max.z
            && other.min.z <= self.max.z
    }
}

impl PathState {
    fn bounds(&self) -> Option<Bounds> {
        let first = *self.points.first()?;
        Some(Bounds::around(&self.points, first, first))
    }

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
        let occluder = Agent {
            radius: 0.0,
            radius_explicit: false,
            height: self.agent.height,
            can_jump: true,
            waypoint_spacing: self.agent.waypoint_spacing,
            costs: BTreeMap::new(),
        };
        let world = Geometry::read(dom, physics, &self.points, &occluder, STEP);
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

    fn refresh_contact(
        &mut self,
        id: InstanceId,
        dom: &mut Dom,
        physics: &mut Physics,
        events: &mut Vec<Transition>,
    ) {
        if self.points.is_empty() {
            return;
        }
        if self.tracked {
            self.refresh(id, dom, physics, events);
            return;
        }
        let occluder = Agent {
            radius: 0.0,
            height: self.agent.height,
            ..Agent::default()
        };
        let world = Geometry::read(dom, physics, &self.points, &occluder, STEP);
        for (i, &point) in self.points.iter().enumerate() {
            self.blocked[i] = world.initial_contact(self.points[i.saturating_sub(1)], point);
        }
        self.tracked = self.blocked.contains(&true);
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
                supports: Vec::new(),
                actions: Vec::new(),
                blocked: Vec::new(),
                revision: 0,
                tracked: false,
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
                state.refresh_contact(id, &mut w.dom, &mut w.physics, &mut events);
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
    compute(lua, id, start, finish)?;
    complete(lua, push_instance(lua, id)?)
}

fn compute_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (start, finish) = endpoints(a)?;
    compute(lua, this, start, finish)?;
    complete(lua, ())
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

fn compute(lua: &Lua, id: InstanceId, start: Vec3, finish: Vec3) -> ApiResult<()> {
    let mut events = Vec::new();
    super::mutate(lua, |w| {
        let mut region = None;
        if let Some(state) = w.navigation.paths.get_mut(&id) {
            state.revision += 1;
            match search::find_path(&mut w.dom, &mut w.physics, start, finish, &state.agent) {
                Some(route) => {
                    state.points = route.points;
                    state.supports = route.supports;
                    state.actions = route.actions;
                }
                None => {
                    state.points = Vec::new();
                    state.supports = Vec::new();
                    state.actions = Vec::new();
                }
            }
            state.blocked = vec![false; state.points.len()];
            region = Some(Bounds::around(&state.points, start, finish));
            let status = if state.points.is_empty() {
                NO_PATH
            } else {
                SUCCESS
            };
            w.dom.set_property(id, status_prop(), Value::Enum(status))?;
        }
        let Some(region) = region else {
            return Ok(());
        };
        for (&other, state) in &mut w.navigation.paths {
            if other == id || w.dom.is_destroyed(other) {
                continue;
            }
            if state.bounds().is_some_and(|area| region.overlaps(area)) {
                if w.signals
                    .has_connections(&SignalKey::event(other, "Blocked"))
                    || w.signals
                        .has_connections(&SignalKey::event(other, "Unblocked"))
                {
                    state.refresh(other, &mut w.dom, &mut w.physics, &mut events);
                } else {
                    let mut ignored = Vec::new();
                    state.refresh(other, &mut w.dom, &mut w.physics, &mut ignored);
                }
                state.tracked |= state.blocked.contains(&true);
            }
        }
        Ok(())
    })?;
    if !events.is_empty() {
        events.sort_unstable_by_key(|event| (event.path, event.index));
        fire_transitions(lua, events);
        drain_deferred(lua);
    }
    Ok(())
}

fn waypoint_data(lua: &Lua, id: InstanceId) -> Vec<(Vec3, Option<Support>, u32)> {
    with_world(lua, |w| {
        w.navigation
            .paths
            .get(&id)
            .map(|s| {
                s.points
                    .iter()
                    .enumerate()
                    .map(|(i, &p)| {
                        (
                            p,
                            s.supports.get(i).copied().flatten(),
                            s.actions.get(i).copied().unwrap_or(WALK),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn displayed(point: Vec3, support: Option<Support>) -> (Vec3, String) {
    match support {
        Some(support) => (
            Vec3::new(point.x, support.top.ceil(), point.z),
            support.material.to_owned(),
        ),
        None => (point, String::new()),
    }
}

fn get_waypoints(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let jump = jump_action();
    let table = lua.create_sequence_from(waypoint_data(lua, this).into_iter().map(
        |(point, support, action)| {
            let (position, mut label) = displayed(point, support);
            if action == jump {
                label = "Jump".into();
            }
            LPathWaypoint {
                position: Vector3(position),
                action,
                label,
            }
        },
    ))?;
    Outcome::ret(lua, table)
}

fn get_point_coordinates(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let table = lua.create_sequence_from(waypoint_data(lua, this).into_iter().map(
        |(point, support, _)| {
            let (position, _) = displayed(point, support);
            crate::runtime::ctx::convert::vector3_to_lua(Vector3(position))
        },
    ))?;
    Outcome::ret(lua, table)
}

fn check_occlusion_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let start = a.number(0)?;
    let answer = with_world(lua, |w| {
        let Some(state) = w.navigation.paths.get(&this) else {
            return Ok(-1);
        };
        if state.points.is_empty() {
            return Ok(-1);
        }
        if !start.is_finite() || start < 1.0 || start > state.points.len() as f64 {
            return Err(ScriptError("Start point value is invalid".into()));
        }
        let from = (start as usize).saturating_sub(1);
        Ok(state
            .blocked
            .iter()
            .enumerate()
            .skip(from)
            .find(|&(_, &blocked)| blocked)
            .map_or(-1, |(i, _)| (i + 1) as i32))
    })?;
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
                agent.radius = positive(&value, "AgentRadius", false)?;
                agent.radius_explicit = true;
            }
            "AgentHeight" => agent.height = positive(&value, "AgentHeight", false)?,
            "AgentCanJump" => match value {
                LuaValue::Boolean(can) => agent.can_jump = can,
                LuaValue::Nil => {}
                other => return Err(cast_error(&other, "bool")),
            },
            "WaypointSpacing" => {
                agent.waypoint_spacing = positive(&value, "WaypointSpacing", true)?
            }
            "Costs" if !value.is_nil() => {
                let costs = dictionary(&value)?;
                for cost in costs.pairs::<LuaValue, LuaValue>() {
                    let (material, weight) = cost?;
                    if let LuaValue::String(material) = material {
                        agent
                            .costs
                            .insert(material.to_string_lossy(), positive(&weight, "cost", true)?);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(agent)
}
