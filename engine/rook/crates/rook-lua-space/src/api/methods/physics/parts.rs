//! World geometry and mechanics on BasePart: closest surface points,
//! resizing (including the deprecated lowercase alias) and torque
//! conversions.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use mlua::{Function, Lua, Table, UserData, UserDataFields, UserDataMethods, Value as LuaValue};
use rook_dom::InstanceId;
use rook_physics::contacts::CollisionSummary;
use rook_types::{NormalId, Vector3};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::api::instance::push_instance;
use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::{Args, number_of};
use crate::runtime::ctx::convert::vector3_to_lua;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, lua_error_message, with_world};
use crate::runtime::threads::spawn;
use crate::runtime::world::MessageType;

mod csg;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("BasePart", "GetClosestPointOnSurface") => closest_point_on_surface,
        ("BasePart", "Resize" | "resize") => resize,
        ("BasePart", "AngularAccelerationToTorque") => angular_acceleration_to_torque,
        ("BasePart", "TorqueToAngularAcceleration") => torque_to_angular_acceleration,
        ("BasePart", "BindToCollisionSummaries") => bind_collision_summaries,
        _ => return csg::native(owner, name),
    })
}

struct Binding {
    part: InstanceId,
    callback: Function,
}

#[derive(Default)]
struct CollisionState {
    next_id: u64,
    bindings: FxHashMap<u64, Binding>,
    driver: bool,
}

type SummaryState = Rc<RefCell<CollisionState>>;

fn summary_state(lua: &Lua) -> SummaryState {
    if let Some(state) = lua.app_data_ref::<SummaryState>() {
        return state.clone();
    }
    let state = SummaryState::default();
    lua.set_app_data(state.clone());
    state
}

fn part_live(lua: &Lua, part: InstanceId) -> bool {
    with_world(lua, |w| {
        w.dom
            .get(part)
            .is_some_and(|instance| !instance.is_destroyed())
    })
}

fn disconnect_binding(lua: &Lua, state: &SummaryState, id: u64) {
    let part = {
        let mut s = state.borrow_mut();
        s.bindings.remove(&id).map(|binding| binding.part)
    };
    let Some(part) = part else {
        return;
    };
    let still_bound = state
        .borrow()
        .bindings
        .values()
        .any(|binding| binding.part == part);
    if !still_bound {
        with_world(lua, |w| w.physics.unsubscribe_collision_summaries(part));
    }
}

struct CollisionConnection {
    state: SummaryState,
    id: u64,
}

impl CollisionConnection {
    fn connected(&self, lua: &Lua) -> bool {
        let part = self
            .state
            .borrow()
            .bindings
            .get(&self.id)
            .map(|binding| binding.part);
        let Some(part) = part else {
            return false;
        };
        if part_live(lua, part) {
            return true;
        }
        disconnect_binding(lua, &self.state, self.id);
        false
    }
}

impl UserData for CollisionConnection {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "RBXScriptConnection");
        f.add_meta_field_with("__tostring", |lua| {
            lua.create_function(|_, _: LuaValue| Ok("Connection"))
        });
        f.add_field_method_get("Connected", |lua, this| Ok(this.connected(lua)));
        f.add_field_method_get("connected", |lua, this| Ok(this.connected(lua)));
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        for name in ["Disconnect", "disconnect"] {
            m.add_method(name, |lua, this, ()| {
                disconnect_binding(lua, &this.state, this.id);
                Ok(())
            });
        }
    }
}

fn ensure_driver(lua: &Lua, state: &SummaryState) -> Result<(), ScriptError> {
    if state.borrow().driver {
        return Ok(());
    }
    state.borrow_mut().driver = true;
    let result = (|| -> mlua::Result<()> {
        let drain_state = state.clone();
        let drain = lua.create_function(move |lua, ()| drain_summaries(lua, &drain_state))?;
        let std: Table = lua.named_registry_value("rook.std")?;
        let task: Table = std.get("task")?;
        let wait: Function = task.get("wait")?;
        let make: Function = lua
            .load(
                r#"
                local wait, drain = ...
                return function()
                    while true do
                        wait()
                        if not drain() then
                            break
                        end
                    end
                end
                "#,
            )
            .set_name("=[rook] collision summaries")
            .call((wait, drain))?;
        let driver: Function = make;
        spawn(lua, driver, ())?;
        Ok(())
    })();
    if let Err(e) = result {
        state.borrow_mut().driver = false;
        return Err(ScriptError(lua_error_message(&e)));
    }
    Ok(())
}

fn summaries_table(lua: &Lua, summaries: &[CollisionSummary]) -> mlua::Result<Table> {
    let list = lua.create_table()?;
    for (i, summary) in summaries.iter().enumerate() {
        let table = lua.create_table()?;
        table.set("Time", summary.time)?;
        table.set(
            "Part0",
            LuaValue::UserData(push_instance(lua, summary.part0)?),
        )?;
        table.set(
            "Part1",
            LuaValue::UserData(push_instance(lua, summary.part1)?),
        )?;
        table.set("Point", vector3_to_lua(Vector3(summary.point)))?;
        table.set("Normal", vector3_to_lua(Vector3(summary.normal)))?;
        table.set(
            "RelativeVelocity",
            vector3_to_lua(Vector3(summary.relative_velocity)),
        )?;
        table.set("Area", f64::from(summary.area))?;
        list.raw_set(i + 1, table)?;
    }
    Ok(list)
}

fn drain_summaries(lua: &Lua, state: &SummaryState) -> mlua::Result<bool> {
    if state.borrow().bindings.is_empty() {
        state.borrow_mut().driver = false;
        return Ok(false);
    }
    let snapshot: Vec<(u64, InstanceId)> = state
        .borrow()
        .bindings
        .iter()
        .map(|(&id, binding)| (id, binding.part))
        .collect();
    let alive: FxHashSet<InstanceId> = with_world(lua, |w| {
        snapshot
            .iter()
            .filter_map(|&(_, part)| {
                w.dom
                    .get(part)
                    .is_some_and(|instance| !instance.is_destroyed())
                    .then_some(part)
            })
            .collect()
    });
    let mut affected: Vec<InstanceId> = Vec::new();
    {
        let mut s = state.borrow_mut();
        let before = s.bindings.len();
        s.bindings
            .retain(|_, binding| alive.contains(&binding.part));
        if s.bindings.len() != before {
            let mut seen = FxHashSet::default();
            for &(_, part) in &snapshot {
                if !alive.contains(&part) && seen.insert(part) {
                    affected.push(part);
                }
            }
        }
    }
    if !affected.is_empty() {
        let unbound: Vec<InstanceId> = affected
            .into_iter()
            .filter(|part| {
                !state
                    .borrow()
                    .bindings
                    .values()
                    .any(|binding| binding.part == *part)
            })
            .collect();
        if !unbound.is_empty() {
            with_world(lua, |w| {
                for part in unbound {
                    w.physics.unsubscribe_collision_summaries(part);
                }
            });
        }
    }
    if state.borrow().bindings.is_empty() {
        state.borrow_mut().driver = false;
        return Ok(false);
    }
    let summaries = with_world(lua, |w| w.physics.take_collision_summaries());
    if summaries.is_empty() {
        return Ok(true);
    }
    let mut by_part: FxHashMap<InstanceId, Vec<CollisionSummary>> = FxHashMap::default();
    for summary in summaries {
        by_part.entry(summary.part0).or_default().push(summary);
    }
    for list in by_part.values_mut() {
        list.sort_by(|a, b| a.time.total_cmp(&b.time));
    }
    let bindings: Vec<(u64, InstanceId, Function)> = state
        .borrow()
        .bindings
        .iter()
        .map(|(&id, binding)| (id, binding.part, binding.callback.clone()))
        .collect();
    for (id, part, callback) in bindings {
        let Some(list) = by_part.get(&part) else {
            continue;
        };
        if !state.borrow().bindings.contains_key(&id) || !part_live(lua, part) {
            continue;
        }
        let table = summaries_table(lua, list)?;
        if let Err(e) = spawn(lua, callback, table) {
            with_world(lua, |w| {
                w.push_log(MessageType::Error, lua_error_message(&e))
            });
        }
    }
    let has_bindings = !state.borrow().bindings.is_empty();
    if !has_bindings {
        state.borrow_mut().driver = false;
    }
    Ok(has_bindings)
}

fn bind_collision_summaries(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let callback = match a.get(0) {
        LuaValue::Function(f) => f.clone(),
        _ => return Err(a.cast_error(0, "Function")),
    };
    let allowed = with_world(lua, |w| {
        w.dom
            .get(this)
            .is_some_and(|instance| !instance.is_destroyed())
            && w.dom
                .find_service("Workspace")
                .is_some_and(|ws| w.dom.is_ancestor_of(ws, this))
    });
    if !allowed {
        return Err(ScriptError(
            "BasePart:BindToCollisionSummaries() - part must be in Workspace".into(),
        ));
    }
    let state = summary_state(lua);
    let id = {
        let mut s = state.borrow_mut();
        let id = s.next_id;
        s.next_id += 1;
        s.bindings.insert(
            id,
            Binding {
                part: this,
                callback,
            },
        );
        id
    };
    with_world(lua, |w| w.physics.subscribe_collision_summaries(this));
    if let Err(e) = ensure_driver(lua, &state) {
        disconnect_binding(lua, &state, id);
        return Err(e);
    }
    let connection = lua
        .create_userdata(CollisionConnection { state, id })
        .map_err(|e| ScriptError(lua_error_message(&e)))?;
    Outcome::ret(lua, LuaValue::UserData(connection))
}

fn vector_arg(a: &Args, i: usize) -> ApiResult<Vec3> {
    match a.get(i) {
        LuaValue::Vector(_) => Ok(a.vector3(i)?.0),
        _ => Err(a.cast_error(i, "Vector3")),
    }
}

fn opt_vector(a: &Args, i: usize) -> ApiResult<Vec3> {
    match a.get(i) {
        mlua::Value::Nil => Ok(Vec3::ZERO),
        _ => vector_arg(a, i),
    }
}

fn closest_point_on_surface(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let point = vector_arg(a, 0)?;
    let found = with_world(lua, |w| {
        if w.dom.class_name(this) == "Terrain" {
            return Err(ScriptError(
                "BasePart:GetClosestPointOnSurface is not supported for Terrain geometry".into(),
            ));
        }
        w.physics
            .closest_point_on_surface(&w.dom, this, point)
            .ok_or_else(|| {
                ScriptError(
                    "BasePart:GetClosestPointOnSurface failed: unsupported collision geometry"
                        .into(),
                )
            })
    })?;
    Outcome::ret(lua, vector3_to_lua(Vector3(found)))
}

fn resize(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let normal_id = a.enum_value(lua, 0, "NormalId")?;
    let normal = NormalId::from_u32(normal_id)
        .ok_or_else(|| ScriptError("Unable to cast double to NormalId".into()))?;
    let delta = number_of(a.get(1))
        .ok_or_else(|| a.cast_error(1, "int"))?
        .round();
    let resized = mutate(lua, |w| {
        w.physics.resize_part(&mut w.dom, this, normal, delta)
    })?;
    Outcome::ret(lua, resized)
}

fn angular_acceleration_to_torque(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let acceleration = vector_arg(a, 0)?;
    let velocity = opt_vector(a, 1)?;
    let torque = with_world(lua, |w| {
        w.physics
            .angular_acceleration_to_torque(&mut w.dom, this, acceleration, velocity)
    });
    Outcome::ret(lua, vector3_to_lua(Vector3(torque)))
}

fn torque_to_angular_acceleration(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let torque = vector_arg(a, 0)?;
    let velocity = opt_vector(a, 1)?;
    let acceleration = with_world(lua, |w| {
        w.physics
            .torque_to_angular_acceleration(&mut w.dom, this, torque, velocity)
    });
    Outcome::ret(lua, vector3_to_lua(Vector3(acceleration)))
}
