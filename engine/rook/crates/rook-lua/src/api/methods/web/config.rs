//! Offline ConfigService and ConfigSnapshot simulation for one server
//! DataModel.
//!
//! Configuration data, per-server testing overrides and snapshot versions
//! live in this Lua state's registry, so sessions never share data and no
//! live Roblox service is queried. Values are owned JSON copies; snapshots
//! keep point-in-time values until Refresh, UpdateAvailable signals newer
//! server versions and per-key signals fire only for keys that changed on
//! Refresh.

use super::ensure_server;
use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, UserData, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;
use rustc_hash::FxHashMap;
use serde_json::Value as Json;

use super::storage_value::{self, JsonError};
use crate::api::instance::push_instance;
use crate::api::methods::RawMethod;
use crate::api::methods::create_instance;
use crate::api::signal::LSignal;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::{SignalKey, SignalKind};
use crate::runtime::threads::fire;

const CLIENT_DENIED: &str = "InvalidClientAccess: ConfigService must be called from server.";
const MAX_KEY_CHARS: usize = 256;
const MAX_VALUE_CHARS: usize = 100_000;

#[derive(Debug)]
struct SnapshotState {
    id: InstanceId,
    version: u64,
    values: FxHashMap<String, Json>,
}

#[derive(Debug, Default)]
struct ConfigState {
    version: u64,
    live: FxHashMap<String, Json>,
    snapshots: Vec<SnapshotState>,
}

#[derive(Debug, Clone)]
struct StateHandle(Rc<RefCell<ConfigState>>);

impl UserData for StateHandle {}

fn state(lua: &Lua) -> ApiResult<StateHandle> {
    if let Some(ud) = lua.named_registry_value::<Option<mlua::AnyUserData>>("rook.config_state")?
        && let Ok(handle) = ud.borrow::<StateHandle>()
    {
        return Ok(handle.clone());
    }
    let handle = StateHandle(Rc::new(RefCell::new(ConfigState::default())));
    let ud = lua.create_userdata(handle.clone())?;
    lua.set_named_registry_value("rook.config_state", ud)?;
    Ok(handle)
}

fn testing_key(a: &Args) -> ApiResult<String> {
    let key = match a.get(0) {
        LuaValue::Table(_) => "{}".to_owned(),
        _ => a.string(0)?,
    };
    if key.chars().count() > MAX_KEY_CHARS {
        return Err(ScriptError(
            "InvalidRequest: config key must be between 1 and 256 characters.".into(),
        ));
    }
    Ok(key)
}

fn value_from_lua(lua: &Lua, value: &LuaValue) -> ApiResult<Json> {
    let json = match storage_value::to_json(lua, value) {
        Ok(json) => json,
        Err(JsonError::TooLarge) => return Err(too_large()),
        Err(_) => {
            return Err(ScriptError(
                "InvalidRequest: config value must be JSON-compatible.".into(),
            ));
        }
    };
    let over = match &json {
        Json::String(text) => text.chars().count() > MAX_VALUE_CHARS,
        Json::Array(_) | Json::Object(_) => serde_json::to_string(&json)
            .map(|text| text.chars().count() > MAX_VALUE_CHARS)
            .unwrap_or(true),
        Json::Null | Json::Bool(_) | Json::Number(_) => false,
    };
    if over {
        return Err(too_large());
    }
    Ok(json)
}

fn too_large() -> ScriptError {
    ScriptError("ValueTooLarge: config value exceeds the 100,000 character limit.".into())
}

fn config_signal(instance: InstanceId, key: &str) -> SignalKey {
    SignalKey {
        instance,
        kind: SignalKind::Marker(format!("config.changed:{key}")),
    }
}

fn effective(value: Option<&Json>) -> Option<&Json> {
    value.filter(|value| !value.is_null())
}

fn notify_update(lua: &Lua, handle: &StateHandle) {
    let snapshots: Vec<InstanceId> = {
        let state = handle.0.borrow();
        state
            .snapshots
            .iter()
            .filter(|snapshot| snapshot.version < state.version)
            .map(|snapshot| snapshot.id)
            .collect()
    };
    for id in snapshots {
        let _ = with_world(lua, |world| {
            world
                .dom
                .set_property_by_name(id, "Outdated", Value::Bool(true))
        });
        fire(lua, &SignalKey::event(id, "UpdateAvailable"), &[]);
    }
}

fn create_snapshot(lua: &Lua, handle: &StateHandle) -> ApiResult<Outcome> {
    let (version, values) = {
        let state = handle.0.borrow();
        (state.version, state.live.clone())
    };
    let id = create_instance(lua, "ConfigSnapshot", "ConfigSnapshot")?;
    with_world(lua, |world| {
        world
            .dom
            .set_property_by_name(id, "Error", Value::Enum(0))?;
        world
            .dom
            .set_property_by_name(id, "Outdated", Value::Bool(false))
    })
    .map_err(ScriptError::from)?;
    handle.0.borrow_mut().snapshots.push(SnapshotState {
        id,
        version,
        values,
    });
    Outcome::ret(lua, push_instance(lua, id)?)
}

fn get_config_async(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, "ConfigService is only available in the game server.")?;
    let handle = state(lua)?;
    create_snapshot(lua, &handle)
}

fn get_config_for_player_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let player = a.opt_instance(0)?.ok_or_else(|| a.missing(0))?;
    let is_player = with_world(lua, |world| world.dom.is_a(player, "Player"));
    if !is_player {
        return Err(ScriptError(
            "Parameter 1 must be Player in GetConfigForPlayerAsync.".into(),
        ));
    }
    let handle = state(lua)?;
    create_snapshot(lua, &handle)
}

fn set_testing_value(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = testing_key(a)?;
    if a.get(1).is_nil() {
        return Err(a.missing(1));
    }
    let value = match storage_value::to_json(lua, a.get(1)) {
        Err(JsonError::Unsupported(_) | JsonError::NonFinite) => {
            return Outcome::ret(lua, ());
        }
        _ => value_from_lua(lua, a.get(1))?,
    };
    let handle = state(lua)?;
    {
        let mut state = handle.0.borrow_mut();
        state.live.insert(key, value);
        state.version += 1;
    }
    notify_update(lua, &handle);
    Outcome::ret(lua, ())
}

fn clear_testing_value(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = testing_key(a)?;
    let handle = state(lua)?;
    let changed = {
        let mut state = handle.0.borrow_mut();
        let removed = state.live.remove(&key).is_some();
        if removed {
            state.version += 1;
        }
        removed
    };
    if changed {
        notify_update(lua, &handle);
    }
    Outcome::ret(lua, ())
}

fn get_value(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = a.string(0)?;
    let handle = state(lua)?;
    let value = handle
        .0
        .borrow()
        .snapshots
        .iter()
        .find(|snapshot| snapshot.id == this)
        .and_then(|snapshot| snapshot.values.get(&key).cloned());
    match value {
        Some(value) => Outcome::ret(lua, storage_value::json_to_lua(lua, &value)?),
        None => Outcome::ret(lua, LuaValue::Nil),
    }
}

fn get_value_changed_signal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = a.string(0)?;
    Outcome::ret(
        lua,
        LSignal {
            instance: this,
            kind: config_signal(this, &key).kind,
        },
    )
}

fn refresh(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let handle = state(lua)?;
    let (live_version, live_values, changed) = {
        let mut state = handle.0.borrow_mut();
        let live_version = state.version;
        let live_values = state.live.clone();
        let Some(snapshot) = state
            .snapshots
            .iter_mut()
            .find(|snapshot| snapshot.id == this)
        else {
            return Err(ScriptError(
                "ConfigSnapshot is not available in this session.".into(),
            ));
        };
        let old_values = std::mem::take(&mut snapshot.values);
        let mut keys: Vec<String> = old_values
            .keys()
            .chain(live_values.keys())
            .cloned()
            .collect();
        keys.sort();
        keys.dedup();
        let changed: Vec<String> = keys
            .into_iter()
            .filter(|key| effective(old_values.get(key)) != effective(live_values.get(key)))
            .collect();
        snapshot.version = live_version;
        snapshot.values = live_values.clone();
        (live_version, live_values, changed)
    };
    let _ = live_version;
    with_world(lua, |world| {
        world
            .dom
            .set_property_by_name(this, "Outdated", Value::Bool(false))?;
        world
            .dom
            .set_property_by_name(this, "Error", Value::Enum(0))
    })
    .map_err(ScriptError::from)?;
    for key in changed {
        let value = match live_values.get(&key) {
            Some(value) => storage_value::json_to_lua(lua, value)?,
            None => LuaValue::Nil,
        };
        fire(lua, &config_signal(this, &key), &[value]);
    }
    Outcome::ret(lua, ())
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("ConfigService", "GetConfigAsync") => get_config_async,
        ("ConfigService", "GetConfigForPlayerAsync") => get_config_for_player_async,
        ("ConfigService", "SetTestingValue") => set_testing_value,
        ("ConfigService", "ClearTestingValue") => clear_testing_value,
        ("ConfigSnapshot", "GetValue") => get_value,
        ("ConfigSnapshot", "GetValueChangedSignal") => get_value_changed_signal,
        ("ConfigSnapshot", "Refresh") => refresh,
        _ => return None,
    })
}
