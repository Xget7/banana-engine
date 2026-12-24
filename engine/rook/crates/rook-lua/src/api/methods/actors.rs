use mlua::{Function, Lua};
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use crate::api::methods::RawMethod;
use crate::api::methods::instances::bindables::copy_values;
use crate::api::signal::LConnection;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::{ConnectionId, SignalKey, SignalKind};
use crate::runtime::threads::{drain_deferred, run_job};
use crate::runtime::world::{Handler, Job};

#[derive(Debug, Default)]
pub(crate) struct Actors {
    pub(crate) bindings: FxHashMap<InstanceId, Vec<ActorBinding>>,
    queued: Vec<(bool, Job)>,
}

#[derive(Debug)]
pub(crate) struct ActorBinding {
    connection: ConnectionId,
    topic: String,
    function: Function,
    parallel: bool,
}

impl Actors {
    pub(crate) fn forget(&mut self, actor: InstanceId) {
        self.bindings.remove(&actor);
    }

    pub(crate) fn forget_connection(&mut self, connection: ConnectionId) {
        self.queued.retain(
            |(_, job)| !matches!(job, Job::ActorMessage { connection: c, .. } if *c == connection),
        );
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

fn send_message(lua: &Lua, actor: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let topic = a.string(0)?;
    let message = a.rest(1);
    let targets: Vec<(ConnectionId, Function, bool)> = with_world(lua, |w| {
        let w = &mut *w;
        let signals = &w.signals;
        let Some(list) = w.actors.bindings.get_mut(&actor) else {
            return Vec::new();
        };
        list.retain(|binding| signals.is_connected(binding.connection));
        list.iter()
            .filter(|binding| binding.topic == topic)
            .map(|b| (b.connection, b.function.clone(), b.parallel))
            .collect()
    });
    if targets.is_empty() {
        // Even with no receiver the tuple is checked at send time.
        let _ = copy_values(lua, &message)?;
        return Outcome::ret(lua, ());
    }
    let mut prepared = Vec::with_capacity(targets.len());
    for (connection, func, parallel) in targets {
        let args = copy_values(lua, &message)?;
        let job = Job::ActorMessage {
            connection,
            func,
            args,
        };
        prepared.push((parallel, job));
    }
    with_world(lua, |w| w.actors.queued.extend(prepared));
    Outcome::ret(lua, ())
}

pub(crate) fn deliver(lua: &Lua) {
    let mut queued = with_world(lua, |w| std::mem::take(&mut w.actors.queued));
    if queued.is_empty() {
        return;
    }
    queued.sort_by_key(|(parallel, _)| *parallel);
    for (_, job) in queued {
        run_job(lua, job);
    }
    drain_deferred(lua);
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Actor", "BindToMessage") => bind_to_message,
        ("Actor", "BindToMessageParallel") => bind_to_message_parallel,
        ("Actor", "SendMessage") => send_message,
        _ => return None,
    })
}
