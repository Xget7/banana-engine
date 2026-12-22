mod geometry;
mod islands;
mod jump;
mod links;
mod mesh;
mod modifiers;
mod search;

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use glam::Vec3;
use mlua::{IntoLuaMulti, Lua, Value as LuaValue};
use rook_dom::{Change, Dom, InstanceId};
use rook_physics::Physics;
use rook_reflection::{PropertyId, database};
use rook_types::{Value, Vector3};
use rustc_hash::{FxHashMap, FxHashSet};

use self::geometry::{
    Geometry, NavSnapshot, NavigationRegion, STEP, Support, WorldChange, query_region,
};
use self::modifiers::Modifier;
use super::RawMethod;
use crate::api::instance::push_instance;
use crate::runtime::ctx::args::{Args, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::scheduler::Queue;
use crate::runtime::signal::{SignalKey, Signals};
use crate::runtime::threads::{drain_deferred, fire};
use crate::runtime::world::{Handler, Job, WaitKind, World};
use crate::types::LPathWaypoint;

#[cfg(test)]
mod contact_tests;

const SUCCESS: u32 = 0;
const NO_PATH: u32 = 5;
const JUMP: &str = "Jump";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Walk,
    Jump,
    Custom(usize),
}

impl Action {
    fn value(self) -> u32 {
        static VALUES: std::sync::LazyLock<[u32; 3]> = std::sync::LazyLock::new(|| {
            let action = database()
                .enum_by_name("PathWaypointAction")
                .expect("PathWaypointAction")
                .id;
            ["Walk", JUMP, "Custom"].map(|name| {
                database()
                    .enum_info(action)
                    .item_value(name)
                    .expect("PathWaypointAction item")
            })
        });
        VALUES[match self {
            Self::Walk => 0,
            Self::Jump => 1,
            Self::Custom(_) => 2,
        }]
    }
}

#[derive(Clone, Debug)]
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

impl Agent {
    fn rate(&self, area: &str) -> f32 {
        self.costs.get(area).copied().unwrap_or(1.0)
    }
}

#[derive(Debug)]
struct PathState {
    agent: Agent,
    points: Vec<Vec3>,
    supports: Vec<Option<Support>>,
    actions: Vec<Action>,
    labels: Vec<Option<Arc<str>>>,
    blocked: Vec<bool>,
    revision: u64,
    tracked: bool,
    retained: bool,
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

    fn walked_runs(&self) -> Vec<Range<usize>> {
        let mut starts = vec![0];
        starts.extend(
            (1..self.points.len())
                .filter(|&i| matches!(self.actions.get(i), Some(Action::Custom(_)))),
        );
        let ends = starts[1..].iter().copied().chain([self.points.len()]);
        starts
            .iter()
            .copied()
            .zip(ends)
            .map(|(a, b)| a..b)
            .collect()
    }

    // Inference: an obstruction between two waypoints belongs to the
    // destination of that segment. Publish transitions in waypoint order.
    fn refresh(
        &mut self,
        id: InstanceId,
        dom: &mut Dom,
        physics: &mut Physics,
        openings: &[Modifier],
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
        for run in self.walked_runs() {
            let first = run.start;
            let world = Geometry::read(
                dom,
                physics,
                &self.points[run.clone()],
                &occluder,
                STEP,
                openings,
            )
            .with_occlusion_coverage(self.agent.radius);
            for i in run {
                let from = self.points[i.saturating_sub(1).max(first)];
                let blocked = !world.clear(from, self.points[i]);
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

    fn refresh_contact(&mut self, dom: &mut Dom, physics: &mut Physics, openings: &[Modifier]) {
        if self.points.is_empty() || self.retained {
            return;
        }
        let occluder = Agent {
            radius: 0.0,
            height: self.agent.height,
            ..Agent::default()
        };
        for run in self.walked_runs() {
            let first = run.start;
            let world = Geometry::read(
                dom,
                physics,
                &self.points[run.clone()],
                &occluder,
                STEP,
                openings,
            )
            .with_occlusion_coverage(self.agent.radius);
            for i in run {
                let from = self.points[i.saturating_sub(1).max(first)];
                self.blocked[i] = world.initial_contact(from, self.points[i]);
            }
        }
        self.tracked = self.blocked.contains(&true);
    }
}

const REFRESH_THRESHOLD: f32 = 0.2;
const CONTACT_DELAY: f64 = 0.25;

#[derive(Debug)]
struct CachedWorld {
    region: NavigationRegion,
    snapshot: NavSnapshot,
}

#[derive(Debug, Default)]
struct WorldCache {
    cached: Option<CachedWorld>,
}

impl WorldCache {
    fn forget(&mut self, id: InstanceId) {
        if let Some(cached) = &mut self.cached {
            cached.snapshot.remove(id);
        }
    }

    fn snapshot(
        &mut self,
        dom: &Dom,
        moved: &FxHashSet<InstanceId>,
        start: Vec3,
        finish: Vec3,
        agent: &Agent,
    ) -> &NavSnapshot {
        let links = links::capture(dom);
        let region = query_region(dom, start, finish, agent, &links);
        let mut current = NavSnapshot::capture_region(dom, region, moved, links);
        match self.cached.take() {
            None => {
                self.cached = Some(CachedWorld {
                    region,
                    snapshot: current,
                });
            }
            Some(cached) => {
                let Some(overlap) = cached.region.intersection(region) else {
                    self.cached = Some(CachedWorld {
                        region,
                        snapshot: current,
                    });
                    return self
                        .cached
                        .as_ref()
                        .map(|cached| &cached.snapshot)
                        .expect("navigation snapshot");
                };
                let rebuild = match current.since_region(&cached.snapshot, overlap) {
                    WorldChange::Structural | WorldChange::FirstMove => true,
                    WorldChange::Translation(distance) => distance >= REFRESH_THRESHOLD,
                };
                if rebuild {
                    current.settle(&cached.snapshot, REFRESH_THRESHOLD);
                    self.cached = Some(CachedWorld {
                        region,
                        snapshot: current,
                    });
                } else {
                    let snapshot =
                        NavSnapshot::merge_region(&cached.snapshot, &current, region, overlap);
                    self.cached = Some(CachedWorld { region, snapshot });
                }
            }
        }
        self.cached
            .as_ref()
            .map(|cached| &cached.snapshot)
            .expect("navigation snapshot")
    }
}

#[derive(Debug, Default)]
pub(crate) struct Navigation {
    paths: FxHashMap<InstanceId, PathState>,
    used: bool,
    checked: u64,
    dirty: bool,
    contact_at: Option<f64>,
    world: WorldCache,
    moved: FxHashSet<InstanceId>,
    joined: FxHashSet<InstanceId>,
    tallest: f32,
}

impl Navigation {
    fn insert(&mut self, path: InstanceId, agent: Agent) {
        self.used = true;
        self.paths.insert(
            path,
            PathState {
                agent,
                points: Vec::new(),
                supports: Vec::new(),
                actions: Vec::new(),
                labels: Vec::new(),
                blocked: Vec::new(),
                revision: 0,
                tracked: false,
                retained: false,
            },
        );
    }

    pub(crate) fn ids(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.paths.keys().copied()
    }

    pub(crate) fn forget(&mut self, path: InstanceId) {
        self.moved.remove(&path);
        self.paths.remove(&path);
    }

    fn admit_joined(&mut self) {
        for id in self.joined.drain() {
            self.moved.remove(&id);
            self.world.forget(id);
        }
    }

    // Also called at trim so changes after the last task step survive it.
    pub(crate) fn note_changes(&mut self, dom: &Dom) {
        let end = dom.journal().end();
        for change in dom.journal().since(self.checked) {
            match change {
                Change::Property { id, property } if *property == cframe_prop() => {
                    self.moved.insert(*id);
                }
                Change::Reparented { subtree, .. } => {
                    for id in subtree {
                        self.moved.remove(id);
                        self.joined.insert(*id);
                    }
                }
                _ => {}
            }
        }
        if self.used && !self.dirty && self.checked < end {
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
                            "PassThrough" => dom.is_a(*id, "PathfindingModifier"),
                            _ => false,
                        }
                    }
                    Change::Reparented { subtree, .. } => subtree
                        .iter()
                        .any(|&id| dom.is_a(id, "BasePart") || dom.is_a(id, "PathfindingModifier")),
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
        w.navigation.admit_joined();
        let now = w.scheduler.now();
        let changed = std::mem::take(&mut w.navigation.dirty);
        if changed {
            let openings = modifiers::openings(&w.dom);
            for (&id, state) in &mut w.navigation.paths {
                if state.tracked
                    && !state.retained
                    && !w.dom.is_destroyed(id)
                    && observed(&w.signals, id)
                {
                    state.refresh(id, &mut w.dom, &mut w.physics, &openings, &mut events);
                }
            }
            w.navigation.contact_at.get_or_insert(now + CONTACT_DELAY);
        }
        if w.navigation.contact_at.is_some_and(|at| now >= at) {
            settle_contacts(w);
        }
    });
    if !events.is_empty() {
        events.sort_unstable_by_key(|event| (event.path, event.index));
        fire_transitions(lua, events);
        drain_deferred(lua);
    }
}

fn observed(signals: &Signals<Handler>, path: InstanceId) -> bool {
    ["Blocked", "Unblocked"]
        .into_iter()
        .any(|event| signals.has_connections(&SignalKey::event(path, event)))
}

fn settle_contacts(w: &mut World) {
    if w.navigation.contact_at.take().is_none() {
        return;
    }
    let openings = modifiers::openings(&w.dom);
    for (&id, state) in &mut w.navigation.paths {
        if !state.tracked && !w.dom.is_destroyed(id) && observed(&w.signals, id) {
            state.refresh_contact(&mut w.dom, &mut w.physics, &openings);
        }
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

fn cframe_prop() -> PropertyId {
    static PROP: std::sync::LazyLock<PropertyId> = std::sync::LazyLock::new(|| {
        let part = database()
            .class_by_name("BasePart")
            .expect("BasePart class")
            .id;
        database()
            .find_canonical_property(part, "CFrame")
            .expect("BasePart.CFrame")
            .id
    });
    *PROP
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
        modifiers::track(&mut w.dom);
        links::track(&mut w.dom);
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
        settle_contacts(w);
        w.navigation.note_changes(&w.dom);
        w.navigation.admit_joined();
        let mut region = None;
        let mut succeeded = false;
        let Navigation {
            paths,
            world,
            moved,
            tallest,
            ..
        } = &mut w.navigation;
        let snapshot = {
            let Some(state) = paths.get(&id) else {
                return Ok(());
            };
            world.snapshot(&w.dom, moved, start, finish, &state.agent)
        };
        if let Some(state) = paths.get_mut(&id) {
            state.revision += 1;
            state.retained = false;
            *tallest = tallest.max(state.agent.height);
            match search::find_path_snapshot(snapshot, start, finish, &state.agent, *tallest) {
                Some(route) => {
                    state.labels = route
                        .points
                        .iter()
                        .zip(&route.actions)
                        .map(|(&point, action)| match action {
                            Action::Custom(link) => Some(snapshot.links()[*link].label().clone()),
                            Action::Jump => Some(JUMP.into()),
                            Action::Walk => snapshot.label_at(point).cloned(),
                        })
                        .collect();
                    state.points = route.points;
                    state.supports = route.supports;
                    state.actions = route.actions;
                }
                None => {
                    state.points = Vec::new();
                    state.supports = Vec::new();
                    state.actions = Vec::new();
                    state.labels = Vec::new();
                }
            }
            state.blocked = vec![false; state.points.len()];
            region = Some(Bounds::around(&state.points, start, finish));
            succeeded = !state.points.is_empty();
            let status = if succeeded { SUCCESS } else { NO_PATH };
            w.dom.set_property(id, status_prop(), Value::Enum(status))?;
        }
        let Some(region) = region else {
            return Ok(());
        };
        let openings = modifiers::openings(&w.dom);
        for (&other, state) in paths.iter_mut() {
            if other == id || w.dom.is_destroyed(other) || (state.retained && !succeeded) {
                continue;
            }
            if state.bounds().is_some_and(|area| region.overlaps(area)) {
                let was_blocked = state.blocked.contains(&true);
                if succeeded {
                    state.retained = false;
                    if observed(&w.signals, other) {
                        state.refresh(other, &mut w.dom, &mut w.physics, &openings, &mut events);
                    } else {
                        let mut ignored = Vec::new();
                        state.refresh(other, &mut w.dom, &mut w.physics, &openings, &mut ignored);
                    }
                } else {
                    let mut ignored = Vec::new();
                    state.refresh(other, &mut w.dom, &mut w.physics, &openings, &mut ignored);
                    if !was_blocked && state.blocked.contains(&true) {
                        state.retained = true;
                    }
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

fn waypoint_data(lua: &Lua, id: InstanceId) -> Vec<LPathWaypoint> {
    with_world(lua, |w| {
        w.navigation
            .paths
            .get(&id)
            .map(|s| {
                s.points
                    .iter()
                    .enumerate()
                    .map(|(i, &point)| {
                        let (position, material) =
                            displayed(point, s.supports.get(i).copied().flatten());
                        LPathWaypoint {
                            position: Vector3(position),
                            action: s.actions.get(i).copied().unwrap_or(Action::Walk).value(),
                            label: (s.labels.get(i).cloned().flatten())
                                .map_or(material, |label| label.to_string()),
                        }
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

#[cfg(test)]
mod tests {
    use crate::Runtime;
    use crate::runtime::scheduler::{Clock, Queue};
    use rook_dom::Dom;

    const PRELUDE: &str = r#"
local service = game:GetService("PathfindingService")
local function box(x, y, z, sx, sy, sz)
    local part = Instance.new("Part")
    part.Anchored = true
    part.Size = Vector3.new(sx, sy, sz)
    part.Position = Vector3.new(x, y, z)
    part.Parent = workspace
    return part
end
local function assert_route(points, expected)
    assert(#points == #expected, "count " .. #points)
    for i, wp in ipairs(points) do
        local p = wp.Position
        local found = string.format("%.4f,%.4f,%.4f", p.X, p.Y, p.Z)
        assert(found == expected[i], i .. " position " .. found)
        assert(wp.Action == Enum.PathWaypointAction.Walk, i .. " action")
    end
end
local function listen(p)
    local events = {}
    p.Blocked:Connect(function(i) table.insert(events, "B" .. i) end)
    p.Unblocked:Connect(function(i) table.insert(events, "U" .. i) end)
    return events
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

    fn collect(rt: &Runtime) {
        for _ in 0..3 {
            rt.restyle();
            rt.lua().gc_collect().unwrap();
            let end = rt.world().dom.journal().end();
            rt.trim_journal(end);
        }
    }

    #[test]
    fn collecting_every_path_keeps_the_navigation_snapshot() {
        for collecting in [false, true] {
            let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
            let run = |body: &str| {
                rt.run_source("Workspace.Script", &format!("{PRELUDE}\n{body}"), None)
                    .unwrap();
                for _ in 0..8 {
                    step(&rt);
                }
            };
            run(r#"
                shared.left = box(-153, 1999.75, 160, 20, 1, 60)
                shared.right = box(-180, 1999.75, 160, 20, 1, 60)
                shared.status = function(shift)
                    shared.left.Position = Vector3.new(-153 - shift, 1999.75, 160)
                    shared.right.Position = Vector3.new(-180 - shift, 1999.75, 160)
                    local path = service:CreatePath({AgentRadius = 2})
                    path:ComputeAsync(
                        Vector3.new(-153 - shift, 2000.5, 160),
                        Vector3.new(-175 - shift, 2000.5, 160)
                    )
                    print(shift, path.Status.Name)
                    path:Destroy()
                end
                shared.status(0)
                shared.status(0.5)
                shared.status(0)
                shared.status(0.03125)
            "#);
            if collecting {
                collect(&rt);
                assert_eq!(rt.world().navigation.ids().count(), 0);
            }
            run("shared.status(0.03125)");
            let log: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
            assert_eq!(
                log,
                [
                    "0 NoPath",
                    "0.5 Success",
                    "0 NoPath",
                    "0.03125 NoPath",
                    "0.03125 NoPath"
                ],
                "collecting {collecting}"
            );
        }
    }

    #[test]
    fn collecting_every_path_keeps_part_changes_noted() {
        for collecting in [false, true] {
            let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
            let run = |body: &str| {
                rt.run_source("Workspace.Script", &format!("{PRELUDE}\n{body}"), None)
                    .unwrap();
            };
            run("service:CreatePath():Destroy()");
            step(&rt);
            if collecting {
                collect(&rt);
                assert_eq!(rt.world().navigation.ids().count(), 0);
            }
            run("box(0, 0, 0, 4, 1, 4)");
            step(&rt);
            assert!(
                rt.world().navigation.contact_at.is_some(),
                "collecting {collecting}"
            );
        }
    }

    #[test]
    fn failed_overlapping_search_retains_obstruction_without_events() {
        scene(
            r#"
        box(0, 100, 0, 50, 1, 16)
        local a, b = Vector3.new(-15, 100.5, 0), Vector3.new(15, 100.5, 0)
        local direct = service:CreatePath({AgentRadius = 1, AgentCanJump = false, WaypointSpacing = math.huge})
        direct:ComputeAsync(a, b)
        assert(direct.Status == Enum.PathStatus.Success, tostring(direct.Status))
        assert(#direct:GetWaypoints() == 2, tostring(#direct:GetWaypoints()))
        local events = listen(direct)
        local wall = box(0, 104.5, 0, 0.5, 8, 16)
        task.wait(0.1)
        assert(#events == 0 and direct:CheckOcclusionAsync(1) == -1)
        local refresh = service:CreatePath({AgentRadius = 1, AgentCanJump = false, WaypointSpacing = math.huge})
        refresh:ComputeAsync(a, b)
        assert(refresh.Status == Enum.PathStatus.NoPath and #refresh:GetWaypoints() == 0)
        local function retained()
            task.wait(0.1)
            assert(#events == 0, table.concat(events, ","))
            assert(direct:CheckOcclusionAsync(1) == 2)
        end
        retained()
        wall.Position += Vector3.new(0, 12, 0)
        retained()
        wall.Position -= Vector3.new(0, 12, 0)
        retained()
        wall.Name = "Same obstruction"
        retained()
        wall:Destroy()
        retained()
        refresh:ComputeAsync(a, b)
        assert(refresh.Status == Enum.PathStatus.Success, tostring(refresh.Status))
        assert(#refresh:GetWaypoints() == 2, tostring(#refresh:GetWaypoints()))
        task.wait(0.1)
        assert(direct:CheckOcclusionAsync(1) == -1)
        assert(#events == 1 and events[1] == "U2", table.concat(events, ","))
        direct:ComputeAsync(a, b)
        assert(direct.Status == Enum.PathStatus.Success, tostring(direct.Status))
        task.wait(0.1)
        assert(direct:CheckOcclusionAsync(1) == -1)
        assert(#events == 1 and events[1] == "U2", table.concat(events, ","))
    "#,
            220,
        );
    }

    #[test]
    fn overlapping_search_past_the_floor_ends_at_its_edge() {
        scene(
            r#"
        box(0, 40, 20, 80, 1, 80)
        local a, b = Vector3.new(-15, 40.5, 20), Vector3.new(15, 40.5, 20)
        local p = service:CreatePath({AgentRadius = 1, WaypointSpacing = 4})
        p:ComputeAsync(a, b)
        assert(p.Status == Enum.PathStatus.Success)
        assert_route(p:GetWaypoints(), {
            "-15.0000,41.0000,20.0000", "-11.0000,41.0000,20.0000", "-7.0000,41.0000,20.0000",
            "-3.0000,41.0000,20.0000", "1.0000,41.0000,20.0000", "5.0000,41.0000,20.0000",
            "9.0000,41.0000,20.0000", "13.0000,41.0000,20.0000", "15.0000,41.0000,20.0000",
        })
        box(0, 44, 20, 2, 8, 26)
        task.wait(0.25)
        local q = service:CreatePath({AgentRadius = 1, WaypointSpacing = 4})
        q:ComputeAsync(a, Vector3.new(15, 40.5, 70))
        assert(q.Status == Enum.PathStatus.Success)
        assert_route(q:GetWaypoints(), {
            "-15.0000,41.0000,20.0000", "-12.6000,41.0000,23.2000", "-10.2000,41.0000,26.4000",
            "-7.8000,41.0000,29.6000", "-5.4000,41.0000,32.8000", "-3.0000,41.0000,36.0000",
            "-0.6000,41.0000,39.2000", "1.8000,41.0000,42.4000", "4.2000,41.0000,45.6000",
            "6.6000,41.0000,48.8000", "9.0000,41.0000,52.0000", "11.4000,41.0000,55.2000",
            "13.8000,41.0000,58.4000", "15.0000,41.0000,60.0000",
        })
    "#,
            160,
        );
    }
}
