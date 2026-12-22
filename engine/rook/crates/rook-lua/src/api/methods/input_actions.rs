//! InputAction and InputBinding (the Input Action System): state queries and
//! scriptable Fire (creator-docs InputAction and InputBinding).

use std::sync::LazyLock;

use mlua::{Lua, Value as LuaValue};
use rook_dom::{Change, InstanceId};
use rook_reflection::{ClassId, PropertyId, database};
use rook_types::{Value, Vector2, Vector3};

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::{from_lua_vector, to_lua};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::{MessageType, World};
use crate::types::LVector2;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("InputAction", "GetState") => get_state,
        ("InputAction", "Fire") => fire_action,
        ("InputBinding", "Fire") => fire_binding,
        _ => return None,
    })
}

/// `Enum.InputActionType` values (creator-docs).
const BOOL: u32 = 0;
const DIRECTION_1D: u32 = 1;
const DIRECTION_2D: u32 = 2;
const DIRECTION_3D: u32 = 3;
const VIEWPORT_POSITION: u32 = 4;

fn action_type(w: &World, action: InstanceId) -> u32 {
    w.dom.enum_property(action, "Type").unwrap_or(BOOL)
}

fn state_property(action_type: u32) -> Option<&'static str> {
    Some(match action_type {
        BOOL => "BoolState",
        DIRECTION_1D => "Direction1DState",
        DIRECTION_2D => "Direction2DState",
        DIRECTION_3D => "Direction3DState",
        VIEWPORT_POSITION => "ViewportPositionState",
        _ => return None,
    })
}

fn zero_state(action_type: u32) -> Value {
    match action_type {
        DIRECTION_1D => Value::Float32(0.0),
        DIRECTION_2D => Value::Vector2(Vector2::new(0.0, 0.0)),
        VIEWPORT_POSITION => Value::Vector2(Vector2::new(-1.0, -1.0)),
        DIRECTION_3D => Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
        _ => Value::Bool(false),
    }
}

fn current_state(w: &World, action: InstanceId) -> Value {
    let kind = action_type(w, action);
    let stored = w
        .input
        .active_actions
        .contains(&action)
        .then(|| w.dom.property_id(action, state_property(kind)?))
        .flatten()
        .and_then(|property| w.dom.property(action, property));
    stored.unwrap_or_else(|| zero_state(kind))
}

fn store_state(w: &mut World, action: InstanceId, value: Value) {
    let kind = action_type(w, action);
    let Some(property) = state_property(kind).and_then(|name| w.dom.property_id(action, name))
    else {
        return;
    };
    if states_equal(&value, &zero_state(kind)) {
        w.input.active_actions.remove(&action);
    } else {
        w.input.active_actions.insert(action);
    }
    w.dom.load_property(action, property, value);
}

struct Watched {
    action_enabled: PropertyId,
    action_type: PropertyId,
    context_enabled: PropertyId,
    binding_type: PropertyId,
    binding: ClassId,
}

static WATCHED: LazyLock<Watched> = LazyLock::new(|| {
    let db = database();
    let class = |name| db.class_by_name(name).expect(name).id;
    let property = |of, name| db.find_property(class(of), name).expect(name).id;
    Watched {
        action_enabled: property("InputAction", "Enabled"),
        action_type: property("InputAction", "Type"),
        context_enabled: property("InputContext", "Enabled"),
        binding_type: property("InputBinding", "Type"),
        binding: class("InputBinding"),
    }
});

pub(crate) enum Pending {
    Retyped(InstanceId),
    Disabled {
        source: InstanceId,
        actions: Vec<InstanceId>,
    },
    Reset(Vec<InstanceId>),
}

pub(crate) fn note_change(w: &World, change: &Change) -> Option<Pending> {
    let active = &w.input.active_actions;
    match change {
        Change::Property { id, property } if *property == WATCHED.action_type => {
            Some(Pending::Retyped(*id))
        }
        _ if active.is_empty() => None,
        Change::Property { id, property } if *property == WATCHED.action_enabled => {
            (active.contains(id) && !enabled(w, *id)).then(|| Pending::Disabled {
                source: *id,
                actions: vec![*id],
            })
        }
        Change::Property { id, property } if *property == WATCHED.context_enabled => {
            (!enabled(w, *id)).then(|| Pending::Disabled {
                source: *id,
                actions: w
                    .dom
                    .descendants(*id)
                    .into_iter()
                    .filter(|action| active.contains(action))
                    .collect(),
            })
        }
        Change::Reparented {
            id,
            new_parent: Some(action),
            ..
        } if active.contains(action) && w.dom.is_a_class(*id, WATCHED.binding) => {
            Some(Pending::Reset(vec![*action]))
        }
        Change::Property { id, property } if *property == WATCHED.binding_type => {
            let action = w.dom.parent(*id).filter(|parent| active.contains(parent))?;
            Some(Pending::Reset(vec![action]))
        }
        Change::Reparented {
            id,
            old_ancestors,
            new_ancestors,
            subtree,
            ..
        } => {
            let left = first_context(w, old_ancestors)?;
            if first_context(w, new_ancestors) == Some(left) {
                return None;
            }
            let moved: Vec<_> = subtree
                .iter()
                .copied()
                .filter(|action| active.contains(action))
                .filter(|&action| !has_context_up_to(w, action, *id))
                .collect();
            (!moved.is_empty()).then_some(Pending::Reset(moved))
        }
        _ => None,
    }
}

pub(crate) fn apply(lua: &Lua, pending: Pending) {
    let result = match pending {
        Pending::Retyped(action) => retyped(lua, action),
        Pending::Reset(actions) => actions
            .into_iter()
            .try_for_each(|action| reset(lua, action)),
        Pending::Disabled { source, actions } => actions.into_iter().try_for_each(|action| {
            if with_world(lua, |w| enabled(w, source)) {
                return Ok(());
            }
            reset(lua, action)
        }),
    };
    if let Err(e) = result {
        with_world(lua, |w| w.push_log(MessageType::Error, e.0));
    }
}

fn reset(lua: &Lua, action: InstanceId) -> ApiResult<()> {
    let default = with_world(lua, |w| {
        (w.input.active_actions.contains(&action) && w.dom.contains(action))
            .then(|| zero_state(action_type(w, action)))
    });
    default.map_or(Ok(()), |state| apply_state(lua, action, &state))
}

fn retyped(lua: &Lua, action: InstanceId) -> ApiResult<()> {
    let state = with_world(lua, |w| {
        w.input.active_actions.remove(&action);
        zero_state(action_type(w, action))
    });
    let payload = state_lua(lua, &state)?;
    fire(lua, &SignalKey::event(action, "StateChanged"), &[payload]);
    Ok(())
}

fn state_from_lua(a: &Args, action_type: u32, caller: &str) -> ApiResult<Value> {
    let v = a.get(0);
    if v.is_nil() {
        return Err(a.missing(0));
    }
    let (kind, expected, state) = match action_type {
        BOOL => ("Bool", "bool", v.as_boolean().map(Value::Bool)),
        DIRECTION_1D => ("Direction1D", "number", number(v)),
        DIRECTION_2D => ("Direction2D", "Vector2", vector2(v)),
        VIEWPORT_POSITION => ("ViewportPosition", "Vector2", vector2(v)),
        DIRECTION_3D => ("Direction3D", "Vector3", vector3(v)),
        _ => return Err(ScriptError("InputAction has an invalid Type".into())),
    };
    state.ok_or_else(|| {
        ScriptError(format!(
            "{caller}:Fire() on InputActionType.{kind} should be called with a {expected} state"
        ))
    })
}

fn number(v: &LuaValue) -> Option<Value> {
    match v {
        LuaValue::Integer(n) => Some(Value::Float32(*n as f32)),
        LuaValue::Number(n) => Some(Value::Float32(*n as f32)),
        _ => None,
    }
}

fn vector2(v: &LuaValue) -> Option<Value> {
    let v = v.as_userdata()?.borrow::<LVector2>().ok()?.0;
    Some(Value::Vector2(Vector2::new(v.x(), v.y())))
}

fn vector3(v: &LuaValue) -> Option<Value> {
    match v {
        LuaValue::Vector(vector) => Some(Value::Vector3(from_lua_vector(*vector))),
        _ => None,
    }
}

fn state_lua(lua: &Lua, value: &Value) -> ApiResult<LuaValue> {
    Ok(to_lua(lua, value, None)?)
}

fn states_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Vector2(x), Value::Vector2(y)) => x.0 == y.0,
        (Value::Vector3(x), Value::Vector3(y)) => x.0 == y.0,
        (Value::Float32(x), Value::Float32(y)) => x.to_bits() == y.to_bits(),
        _ => a == b,
    }
}

fn enabled(w: &World, id: InstanceId) -> bool {
    w.dom.bool_property(id, "Enabled") == Some(true)
}

fn context(w: &World, action: InstanceId) -> Option<InstanceId> {
    std::iter::successors(w.dom.parent(action), |&node| w.dom.parent(node))
        .find(|&node| w.dom.class_name(node) == "InputContext")
}

fn first_context(w: &World, nodes: &[InstanceId]) -> Option<InstanceId> {
    nodes
        .iter()
        .copied()
        .find(|&node| w.dom.class_name(node) == "InputContext")
}

fn has_context_up_to(w: &World, action: InstanceId, top: InstanceId) -> bool {
    let mut node = action;
    while node != top {
        let Some(parent) = w.dom.parent(node) else {
            return false;
        };
        if w.dom.class_name(parent) == "InputContext" {
            return true;
        }
        node = parent;
    }
    false
}

/// Apply `state` to `action` and fire its signals; the caller has checked
/// the action can receive it. Same-state fires are deduplicated.
pub(crate) fn apply_state(lua: &Lua, action: InstanceId, state: &Value) -> ApiResult<()> {
    let (kind, old, changed) = with_world(lua, |w| {
        let kind = action_type(w, action);
        let old = current_state(w, action);
        let changed = !states_equal(&old, state);
        if changed {
            store_state(w, action, state.clone());
        }
        (kind, old, changed)
    });
    if !changed {
        return Ok(());
    }
    let payload = state_lua(lua, state)?;
    if kind == BOOL {
        match (&old, state) {
            (Value::Bool(false), Value::Bool(true)) => {
                fire(lua, &SignalKey::event(action, "Pressed"), &[]);
            }
            (Value::Bool(true), Value::Bool(false)) => {
                fire(lua, &SignalKey::event(action, "Released"), &[]);
            }
            _ => {}
        }
    }
    fire(lua, &SignalKey::event(action, "StateChanged"), &[payload]);
    Ok(())
}

pub(crate) fn check_action_receives(w: &World, action: InstanceId) -> bool {
    enabled(w, action) && context(w, action).is_none_or(|context| enabled(w, context))
}

fn get_state(lua: &Lua, action: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let value = with_world(lua, |w| current_state(w, action));
    let payload = state_lua(lua, &value)?;
    Outcome::ret(lua, payload)
}

/// InputAction:Fire(state): deprecated, equivalent to a Scriptable
/// InputBinding:Fire on the action itself.
fn fire_action(lua: &Lua, action: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.get(0).is_nil() {
        return Err(a.missing(0));
    }
    let (kind, has_context) = with_world(lua, |w| {
        (action_type(w, action), context(w, action).is_some())
    });
    if !has_context {
        return Outcome::ret(lua, ());
    }
    let state = state_from_lua(a, kind, "Action")?;
    let allowed = with_world(lua, |w| check_action_receives(w, action));
    if allowed {
        apply_state(lua, action, &state)?;
    }
    Outcome::ret(lua, ())
}

const SCRIPTABLE: u32 = 1;

/// InputBinding:Fire(state): scriptable bindings only, updating the
/// parent InputAction when it and its context are enabled.
fn fire_binding(lua: &Lua, binding: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (action, binding_type, kind) = with_world(lua, |w| {
        let action = w
            .dom
            .parent(binding)
            .filter(|&parent| w.dom.class_name(parent) == "InputAction");
        let binding_type = w.dom.enum_property(binding, "Type").unwrap_or(0);
        let kind = action.map(|action| action_type(w, action));
        (action, binding_type, kind)
    });
    if binding_type != SCRIPTABLE {
        return Err(ScriptError(
            "InputBinding:Fire() can only be called when Type is Scriptable".into(),
        ));
    }
    let (Some(action), Some(kind)) = (action, kind) else {
        return Outcome::ret(lua, ());
    };
    let state = state_from_lua(a, kind, "InputBinding")?;
    let allowed = with_world(lua, |w| check_action_receives(w, action));
    if allowed {
        apply_state(lua, action, &state)?;
    }
    Outcome::ret(lua, ())
}
