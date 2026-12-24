//! Offline MessagingService simulation for a single server DataModel.
//!
//! Topics and subscriptions live in this Lua state's registry, so each
//! session is isolated and no message touches Roblox's live messaging
//! service. Publish copies the JSON-compatible payload per subscriber and
//! delivers asynchronously through the DataModel's deferred queue.

use super::ensure_server;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mlua::{AnyUserData, Function, Lua, MultiValue, UserData, Value as LuaValue};
use rook_dom::InstanceId;
use serde_json::Value as Json;

use super::storage_connection::SignalConnection;
use super::storage_value::{self, JsonError};
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::Job;

const CLIENT_DENIED: &str = "MessagingService can only be executed by game server";
const MAX_TOPIC_CHARS: usize = 80;
const MAX_MESSAGE_BYTES: usize = 1024;

#[derive(Debug)]
struct Subscription {
    id: u64,
    topic: String,
    callback: Function,
    active: Rc<Cell<bool>>,
}

#[derive(Debug)]
struct MessagingState {
    subscriptions: Vec<Subscription>,
    next_id: u64,
    base_epoch_ms: i64,
}

#[derive(Debug, Clone)]
struct StateHandle(Rc<RefCell<MessagingState>>);

impl UserData for StateHandle {}

fn base_epoch_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as i64)
}

fn state(lua: &Lua) -> ApiResult<StateHandle> {
    if let Some(ud) = lua.named_registry_value::<Option<AnyUserData>>("rook.messaging_state")?
        && let Ok(handle) = ud.borrow::<StateHandle>()
    {
        return Ok(handle.clone());
    }
    let handle = StateHandle(Rc::new(RefCell::new(MessagingState {
        subscriptions: Vec::new(),
        next_id: 0,
        base_epoch_ms: base_epoch_ms(),
    })));
    let ud = lua.create_userdata(handle.clone())?;
    lua.set_named_registry_value("rook.messaging_state", ud)?;
    Ok(handle)
}

fn topic_arg(a: &Args, index: usize) -> ApiResult<String> {
    let topic = a.string(index)?;
    let length = topic.chars().count();
    if length > MAX_TOPIC_CHARS {
        return Err(ScriptError(format!(
            "MessagingService: Topic names cannot be more than {MAX_TOPIC_CHARS} characters."
        )));
    }
    if length == 0 {
        return Err(ScriptError(
            "InvalidRequest: topic must be between 1 and 80 characters.".into(),
        ));
    }
    Ok(topic)
}

fn message_value(lua: &Lua, value: &LuaValue) -> ApiResult<Json> {
    let json = match storage_value::to_json(lua, value) {
        Ok(json) => json,
        Err(JsonError::TooLarge) => {
            return Err(ScriptError(
                "InvalidRequest: message size exceeds limit (1 kB).".into(),
            ));
        }
        Err(_) => {
            return Err(ScriptError(
                "InvalidRequest: Unable to convert value to json.".into(),
            ));
        }
    };
    let Ok(serialized) = serde_json::to_vec(&json) else {
        return Err(ScriptError(
            "InvalidRequest: Unable to convert value to json.".into(),
        ));
    };
    if serialized.len() > MAX_MESSAGE_BYTES {
        return Err(ScriptError(
            "InvalidRequest: message size exceeds limit (1 kB).".into(),
        ));
    }
    Ok(json)
}

fn sent_seconds(lua: &Lua, handle: &StateHandle) -> f64 {
    let elapsed = with_world(lua, |world| world.scheduler.now());
    let base = handle.0.borrow().base_epoch_ms;
    (base as f64) / 1000.0 + elapsed
}

fn publish_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let topic = topic_arg(a, 0)?;
    if a.len() < 2 {
        return Err(a.missing(1));
    }
    let payload = message_value(lua, a.get(1))?;
    let handle = state(lua)?;
    let sent = sent_seconds(lua, &handle);
    let subscribers: Vec<(Rc<Cell<bool>>, Function)> = {
        let mut state = handle.0.borrow_mut();
        state
            .subscriptions
            .retain(|subscription| subscription.active.get());
        state
            .subscriptions
            .iter()
            .filter(|subscription| subscription.active.get() && subscription.topic == topic)
            .map(|subscription| (subscription.active.clone(), subscription.callback.clone()))
            .collect()
    };
    for (active, callback) in subscribers {
        if !active.get() {
            continue;
        }
        let data = storage_value::json_to_lua(lua, &payload)?;
        let message = lua.create_table()?;
        message.set("Data", data)?;
        message.set("Sent", sent)?;
        let wrapper = lua.create_function(move |_, args: MultiValue| {
            if !active.get() {
                return Ok(MultiValue::new());
            }
            callback.call::<MultiValue>(args)
        })?;
        with_world(lua, |world| {
            world.scheduler.defer(Job::Call {
                func: wrapper,
                args: vec![LuaValue::Table(message)],
                legacy_since: None,
            });
        });
    }
    Outcome::ret(lua, ())
}

fn subscribe_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let topic = topic_arg(a, 0)?;
    let callback = a.function(1)?;
    let handle = state(lua)?;
    let active = Rc::new(Cell::new(true));
    let id = {
        let mut state = handle.0.borrow_mut();
        state
            .subscriptions
            .retain(|subscription| subscription.active.get());
        state.next_id += 1;
        let id = state.next_id;
        state.subscriptions.push(Subscription {
            id,
            topic,
            callback,
            active: active.clone(),
        });
        id
    };
    let weak = Rc::downgrade(&handle.0);
    let active_holder = active.clone();
    let disconnect: Rc<dyn Fn()> = Rc::new(move || {
        active_holder.set(false);
        if let Some(state) = weak.upgrade() {
            state
                .borrow_mut()
                .subscriptions
                .retain(|subscription| subscription.id != id);
        }
    });
    let connection = SignalConnection::new(active, disconnect);
    let userdata = lua.create_userdata(connection)?;
    Outcome::ret(lua, userdata)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("MessagingService", "PublishAsync") => publish_async,
        ("MessagingService", "SubscribeAsync") => subscribe_async,
        _ => return None,
    })
}
