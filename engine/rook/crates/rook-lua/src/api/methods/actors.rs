//! Actor messaging (`BindToMessage`, `BindToMessageParallel`, `SendMessage`).
//! Rook runs one VM per DataModel, so parallel bindings share the serial
//! phase; messages are still copied per binding at send time and delivered
//! asynchronously through the deferred queue, as Roblox documents for
//! communication across Actor VMs.

use mlua::{Function, Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::api::methods::RawMethod;
use crate::api::methods::instances::bindables::copy_values;
use crate::api::signal::LConnection;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::{ConnectionId, SignalKey, SignalKind};
use crate::runtime::world::{Handler, Job};

#[derive(Debug, Default)]
pub(crate) struct Actors {
    pub(crate) bindings: FxHashMap<InstanceId, Vec<ActorBinding>>,
}

#[derive(Debug)]
pub(crate) struct ActorBinding {
    connection: ConnectionId,
    topic: String,
    function: Function,
    #[allow(
        dead_code,
        reason = "recorded for execution-context parity; Rook runs one serial VM"
    )]
    parallel: bool,
}

impl Actors {
    pub(crate) fn forget(&mut self, actor: InstanceId) {
        self.bindings.remove(&actor);
    }

    pub(crate) fn forget_connection(&mut self, connection: ConnectionId) {
        for list in self.bindings.values_mut() {
            list.retain(|binding| binding.connection != connection);
        }
        self.bindings.retain(|_, list| !list.is_empty());
    }
}

fn require_actor_script(lua: &Lua, actor: InstanceId, method: &str) -> ApiResult<()> {
    let ok = crate::api::scripts::calling_script(lua)
        .is_some_and(|script| with_world(lua, |w| w.dom.is_ancestor_of(actor, script)));
    if ok {
        Ok(())
    } else {
        Err(ScriptError(format!(
            "Calling {method} on an Actor is only allowed in scripts that are a descendent of that Actor"
        )))
    }
}

fn bind(
    lua: &Lua,
    actor: InstanceId,
    a: &Args,
    parallel: bool,
    method: &str,
) -> ApiResult<Outcome> {
    let topic = a.string(0)?;
    let func = a.function(1)?;
    require_actor_script(lua, actor, method)?;
    let connection = with_world(lua, |w| {
        let w = &mut *w;
        let signals = &w.signals;
        w.actors.bindings.retain(|_, list| {
            list.retain(|binding| signals.is_connected(binding.connection));
            !list.is_empty()
        });
        let connection = w.signals.connect(
            SignalKey {
                instance: actor,
                kind: SignalKind::ActorBinding,
            },
            Handler::Call(func.clone()),
            false,
        );
        w.actors
            .bindings
            .entry(actor)
            .or_default()
            .push(ActorBinding {
                connection,
                topic,
                function: func,
                parallel,
            });
        connection
    });
    Outcome::ret(lua, LConnection(connection))
}

fn bind_to_message(lua: &Lua, actor: InstanceId, a: &Args) -> ApiResult<Outcome> {
    bind(lua, actor, a, false, "BindToMessage")
}

fn bind_to_message_parallel(lua: &Lua, actor: InstanceId, a: &Args) -> ApiResult<Outcome> {
    bind(lua, actor, a, true, "BindToMessageParallel")
}

/// Functions bind to a VM and cannot cross the actor boundary.
fn reject_functions(values: &[LuaValue]) -> Result<(), ScriptError> {
    let mut seen = FxHashSet::default();
    for value in values {
        reject_in(value, &mut seen)?;
    }
    Ok(())
}

fn reject_in(value: &LuaValue, seen: &mut FxHashSet<usize>) -> Result<(), ScriptError> {
    match value {
        LuaValue::Function(_) => Err(ScriptError(
            "Functions cannot be sent in Actor messages".into(),
        )),
        LuaValue::Table(table) => {
            let address = table.to_pointer() as usize;
            if !seen.insert(address) {
                return Ok(());
            }
            for pair in table.clone().pairs::<LuaValue, LuaValue>() {
                let (key, val) =
                    pair.map_err(|e| ScriptError(crate::runtime::ctx::lua_error_message(&e)))?;
                reject_in(&key, seen)?;
                reject_in(&val, seen)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn send_message(lua: &Lua, actor: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let topic = a.string(0)?;
    let message = a.rest(1);
    reject_functions(&message)?;
    let targets: Vec<(ConnectionId, Function)> = with_world(lua, |w| {
        let w = &mut *w;
        let signals = &w.signals;
        let Some(list) = w.actors.bindings.get_mut(&actor) else {
            return Vec::new();
        };
        list.retain(|binding| signals.is_connected(binding.connection));
        list.iter()
            .filter(|binding| binding.topic == topic)
            .map(|binding| (binding.connection, binding.function.clone()))
            .collect()
    });
    if targets.is_empty() {
        // Even with no receiver the tuple is checked at send time.
        let _ = copy_values(lua, &message)?;
        return Outcome::ret(lua, ());
    }
    let mut prepared = Vec::with_capacity(targets.len());
    for (connection, function) in targets {
        let args = copy_values(lua, &message)?;
        prepared.push((connection, function, args));
    }
    with_world(lua, |w| {
        for (connection, function, args) in prepared {
            w.scheduler.defer(Job::ActorMessage {
                connection,
                func: function,
                args,
            });
        }
    });
    Outcome::ret(lua, ())
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Actor", "BindToMessage") => bind_to_message,
        ("Actor", "BindToMessageParallel") => bind_to_message_parallel,
        ("Actor", "SendMessage") => send_message,
        _ => return None,
    })
}
