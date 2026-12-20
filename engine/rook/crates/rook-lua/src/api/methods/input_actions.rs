//! InputAction and InputBinding (the Input Action System): state queries and
//! scriptable Fire (creator-docs InputAction and InputBinding).

use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::{Value, Vector2, Vector3};

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::{from_lua_vector, to_lua};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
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

fn action_type(w: &crate::runtime::world::World, action: InstanceId) -> u32 {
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
        DIRECTION_2D | VIEWPORT_POSITION => Value::Vector2(Vector2::new(0.0, 0.0)),
        DIRECTION_3D => Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
        _ => Value::Bool(false),
    }
}

fn current_state(w: &crate::runtime::world::World, action: InstanceId) -> Value {
    let kind = action_type(w, action);
    let Some(prop) = state_property(kind) else {
        return Value::Bool(false);
    };
    let Some(pid) = w.dom.property_id(action, prop) else {
        return zero_state(kind);
    };
    w.dom
        .property(action, pid)
        .unwrap_or_else(|| zero_state(kind))
}

fn store_state(w: &mut crate::runtime::world::World, action: InstanceId, value: Value) {
    let kind = action_type(w, action);
    let Some(prop) = state_property(kind) else {
        return;
    };
    if let Some(pid) = w.dom.property_id(action, prop) {
        w.dom.load_property(action, pid, value);
    }
}

/// Reset an action's state without firing signals, as disabling it does.
pub(crate) fn reset_state(w: &mut crate::runtime::world::World, action: InstanceId) {
    let zero = zero_state(action_type(w, action));
    store_state(w, action, zero);
}

fn reset_all_states(w: &mut crate::runtime::world::World, action: InstanceId) {
    for kind in [
        BOOL,
        DIRECTION_1D,
        DIRECTION_2D,
        DIRECTION_3D,
        VIEWPORT_POSITION,
    ] {
        let Some(prop) = state_property(kind) else {
            continue;
        };
        if let Some(pid) = w.dom.property_id(action, prop) {
            w.dom.load_property(action, pid, zero_state(kind));
        }
    }
}

/// Property writes with side effects for InputAction and InputContext:
/// disabling an action resets its state, and disabling a context resets
/// the state of every descendant action (creator-docs InputAction.Enabled
/// and InputContext.Enabled).
pub(crate) fn property_set(
    w: &mut crate::runtime::world::World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Result<(), rook_dom::DomError>> {
    match w.dom.class_name(id) {
        "InputAction" if name == "Enabled" || name == "Type" => {
            let result = w.dom.set_property_by_name(id, name, value.clone());
            if result.is_ok() {
                if name == "Type" {
                    reset_all_states(w, id);
                } else if value.as_bool() == Some(false) {
                    reset_state(w, id);
                }
            }
            Some(result)
        }
        "InputContext" if name == "Enabled" && value.as_bool() == Some(false) => {
            let result = w.dom.set_property_by_name(id, name, value.clone());
            if result.is_ok() {
                for action in w.dom.descendants(id) {
                    if w.dom.class_name(action) == "InputAction" {
                        reset_all_states(w, action);
                    }
                }
            }
            Some(result)
        }
        _ => None,
    }
}

fn state_from_lua(lua: &Lua, a: &Args, action_type: u32) -> ApiResult<Value> {
    let v = a.get(0);
    if v.is_nil() {
        return Err(a.missing(0));
    }
    Ok(match action_type {
        BOOL => match v {
            LuaValue::Boolean(b) => Value::Bool(*b),
            _ => return Err(a.wrong(0, "boolean")),
        },
        DIRECTION_1D => match v {
            LuaValue::Integer(n) => Value::Float32(*n as f32),
            LuaValue::Number(n) => Value::Float32(*n as f32),
            _ => return Err(a.wrong(0, "number")),
        },
        DIRECTION_2D | VIEWPORT_POSITION => {
            let v2 = a.userdata::<LVector2>(0, "Vector2")?.0;
            Value::Vector2(Vector2::new(v2.x(), v2.y()))
        }
        DIRECTION_3D => match v {
            LuaValue::Vector(vector) => Value::Vector3(from_lua_vector(*vector)),
            _ => return Err(a.wrong(0, "Vector3")),
        },
        _ => {
            let _ = lua;
            return Err(ScriptError("InputAction has an invalid Type".into()));
        }
    })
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

fn action_enabled(w: &crate::runtime::world::World, action: InstanceId) -> bool {
    w.dom.bool_property(action, "Enabled") == Some(true)
}

fn context_enabled(w: &crate::runtime::world::World, action: InstanceId) -> bool {
    let Some(mut node) = w.dom.parent(action) else {
        return true;
    };
    loop {
        if w.dom.class_name(node) == "InputContext" {
            return w.dom.bool_property(node, "Enabled") == Some(true);
        }
        match w.dom.parent(node) {
            Some(parent) => node = parent,
            None => return true,
        }
    }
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
    fire(lua, &SignalKey::event(action, "StateChanged"), &[payload]);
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
    Ok(())
}

pub(crate) fn check_action_receives(w: &crate::runtime::world::World, action: InstanceId) -> bool {
    action_enabled(w, action) && context_enabled(w, action)
}

fn get_state(lua: &Lua, action: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let value = with_world(lua, |w| current_state(w, action));
    let payload = state_lua(lua, &value)?;
    Outcome::ret(lua, payload)
}

/// InputAction:Fire(state): deprecated, equivalent to a Scriptable
/// InputBinding:Fire on the action itself.
fn fire_action(lua: &Lua, action: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let kind = with_world(lua, |w| action_type(w, action));
    let state = state_from_lua(lua, a, kind)?;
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
            "InputBinding:Fire() can only be called on a Scriptable binding".into(),
        ));
    }
    let (Some(action), Some(kind)) = (action, kind) else {
        return Err(ScriptError(
            "InputBinding:Fire() requires a parent InputAction".into(),
        ));
    };
    let state = state_from_lua(lua, a, kind)?;
    let allowed = with_world(lua, |w| check_action_receives(w, action));
    if allowed {
        apply_state(lua, action, &state)?;
    }
    Outcome::ret(lua, ())
}
