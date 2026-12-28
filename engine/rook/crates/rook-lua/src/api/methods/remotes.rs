//! RemoteEvent, UnreliableRemoteEvent and RemoteFunction.
//!
//! Calls are queued in the World's outbox; the session delivers them to
//! the other DataModel (creator-docs "Remote events and callbacks").
//! Error texts are Inference.

use mlua::{Lua, MultiValue, Value as LuaValue};
use rook_dom::InstanceId;

use super::RawMethod;
use crate::net::{NetValue, RemoteKind, RemoteMessage, pack, size_within};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, with_world};
use crate::runtime::world::MessageType;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("RemoteEvent" | "UnreliableRemoteEvent", "FireServer") => fire_server,
        ("RemoteEvent" | "UnreliableRemoteEvent", "FireClient") => fire_client,
        ("RemoteEvent" | "UnreliableRemoteEvent", "FireAllClients") => fire_all_clients,
        ("Player", "GetNetworkPing") => network_ping,
        _ => return None,
    })
}

pub(crate) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    Some(match (owner, name) {
        ("RemoteFunction", "InvokeServer") => {
            r#"local std = ...
            local invoke, unpack = std.invoke, std.table.unpack
            return function(self, ...)
                local ok, results = invoke(self, "server", nil, ...)
                if not ok then error(results, 0) end
                return unpack(results, 1, results.n)
            end"#
        }
        ("RemoteFunction", "InvokeClient") => {
            r#"local std = ...
            local invoke, unpack = std.invoke, std.table.unpack
            return function(self, player, ...)
                local ok, results = invoke(self, "client", player, ...)
                if not ok then error(results, 0) end
                return unpack(results, 1, results.n)
            end"#
        }
        _ => return None,
    })
}

/// The player's round-trip time in seconds. A session's server and clients
/// share one process and messages cross between them within a step, so
/// nothing is added on top of the step itself.
fn network_ping(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, 0.0)
}

fn is_client(lua: &Lua) -> bool {
    with_world(lua, |w| w.is_client)
}

fn outside(lua: &Lua, remote: InstanceId) -> bool {
    with_world(lua, |w| !w.dom.is_ancestor_of(w.dom.root(), remote))
}

fn push(lua: &Lua, remote: InstanceId, kind: RemoteKind, args: &[LuaValue]) -> ApiResult<()> {
    let args = pack(lua, args)?;
    if with_world(lua, |w| w.dom.class_name(remote) == "UnreliableRemoteEvent") {
        let limit = with_world(lua, |w| w.unreliable_limit);
        if let Some(over) = size_over(&args, limit) {
            with_world(lua, |w| {
                let name = w.dom.full_name(remote);
                w.push_log(
                    MessageType::Warning,
                    format!("{name}: the payload is {over} bytes over the limit of {limit} bytes and was dropped"),
                );
            });
            return Ok(());
        }
    }
    with_world(lua, |w| {
        w.push_remote(RemoteMessage {
            remote: Some(remote),
            kind,
            args,
        });
    });
    Ok(())
}

fn size_over(args: &[NetValue], limit: usize) -> Option<usize> {
    size_within(args, usize::MAX)
        .and_then(|size| size.checked_sub(limit))
        .filter(|over| *over > 0)
}

fn player_arg(lua: &Lua, a: &Args, method: &str) -> ApiResult<InstanceId> {
    let player = a.opt_instance(0).ok().flatten();
    match player {
        Some(p) if with_world(lua, |w| w.dom.is_a(p, "Player")) => Ok(p),
        _ => Err(ScriptError(format!(
            "{method}: player argument must be a Player object"
        ))),
    }
}

fn fire_server(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !is_client(lua) {
        if outside(lua, this) {
            return Outcome::ret(lua, ());
        }
        return Err("FireServer can only be called from the client".into());
    }
    push(lua, this, RemoteKind::FireServer, &a.rest(0))?;
    Outcome::ret(lua, ())
}

fn fire_client(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if outside(lua, this) {
        return Outcome::ret(lua, ());
    }
    if is_client(lua) {
        return Err("FireClient can only be called from the server".into());
    }
    let player = player_arg(lua, a, "FireClient")?;
    push(lua, this, RemoteKind::FireClient { player }, &a.rest(1))?;
    Outcome::ret(lua, ())
}

fn fire_all_clients(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if outside(lua, this) {
        return Outcome::ret(lua, ());
    }
    if is_client(lua) {
        return Err("FireAllClients can only be called from the server".into());
    }
    push(lua, this, RemoteKind::FireAllClients, &a.rest(0))?;
    Outcome::ret(lua, ())
}

/// `std.invoke(remote, "server" | "client", player, ...)`: queue an invoke
/// and yield until the reply resumes this thread with `(ok, results)`.
fn invoke(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "Invoke");
    let remote = a.instance(0)?;
    let target = a.string(1)?;
    let client = is_client(lua);
    let detached = outside(lua, remote);
    let invoked = match target.as_str() {
        "server" if detached => return Ok(Outcome::Yield),
        "server" if !client => {
            return Err("InvokeServer can only be called from the client".into());
        }
        "server" => None,
        _ => {
            if a.rest(2).first().is_none_or(LuaValue::is_nil) {
                return Err("Argument 1 missing or nil".into());
            }
            let player = a
                .opt_instance(2)
                .ok()
                .flatten()
                .filter(|p| with_world(lua, |w| w.dom.is_a(*p, "Player")))
                .ok_or_else(|| {
                    ScriptError("Argument 1 is invalid: expected 'Player' instance type".into())
                })?;
            if detached {
                return Ok(Outcome::Yield);
            }
            if client {
                return Err("InvokeClient can only be called from the server".into());
            }
            Some(player)
        }
    };
    let call = with_world(lua, |w| {
        w.next_call += 1;
        w.next_call
    });
    let kind = match invoked {
        Some(player) => RemoteKind::InvokeClient { player, call },
        None => RemoteKind::InvokeServer { call },
    };
    push(lua, remote, kind, &a.rest(3))?;
    let thread = lua.current_thread();
    with_world(lua, |w| {
        w.pending_calls.insert(call, thread);
    });
    Ok(Outcome::Yield)
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let std: mlua::Table = lua.named_registry_value("rook.std")?;
    super::instances::bindables::install(lua, &std)?;
    std.set("invoke", api_fn(lua, invoke)?)?;
    std.set(
        "reply",
        lua.create_function(
            |lua, (call, ok, rest): (u64, bool, mlua::Variadic<LuaValue>)| {
                let silent = !ok
                    && matches!(
                        rest.first(),
                        Some(LuaValue::Nil | LuaValue::Table(_)) | None
                    );
                let sent: &[LuaValue] = if silent { &[] } else { &rest };
                let (ok, mut args) = match pack(lua, sent) {
                    Ok(args) => (ok, args),
                    Err(e) => (false, vec![NetValue::String(e.0.into_bytes())]),
                };
                if silent {
                    args.push(NetValue::String(Vec::new()));
                }
                with_world(lua, |w| {
                    w.push_remote(RemoteMessage {
                        remote: None,
                        kind: RemoteKind::Reply { call, ok },
                        args,
                    });
                });
                Ok(())
            },
        )?,
    )?;
    // `std.wait_for_callback(object, name)`: the callback, once one is set.
    // Invokes queue until then (creator-docs BindableFunction.OnInvoke,
    // RemoteFunction.OnServerInvoke); Rook checks once per frame.
    let wait_for_callback: mlua::Function = lua
        .load(
            r#"
            local std = ...
            local registered_callback, wait, error = std.registered_callback, std.task.wait, std.error
            return function(object, name)
                local callback, outlives, abandoned = registered_callback(object, name)
                while not callback do
                    wait()
                    callback, outlives, abandoned = registered_callback(object, name)
                end
                if abandoned then
                    error(
                        "Script that implemented this callback has been destroyed while calling async callback",
                        0
                    )
                end
                return callback, outlives
            end
            "#,
        )
        .set_name("=[rook] wait_for_callback")
        .call(std.clone())?;
    std.set("wait_for_callback", wait_for_callback)?;
    // Runs an incoming invoke on the receiving side: waits for the callback,
    // calls it, and sends back the results or the error.
    let runner: mlua::Function = lua
        .load(
            r#"
            local std = ...
            local wait_for_callback, reply, pcall, pack, unpack =
                std.wait_for_callback, std.reply, std.pcall, std.table.pack, std.table.unpack
            local continue_as = std.continue_as
            return function(remote, name, call, ...)
                local found, callback, outlives = pcall(wait_for_callback, remote, name)
                if not found then
                    reply(call, false, callback)
                    return
                end
                continue_as(callback, outlives)
                local results = pack(pcall(callback, ...))
                reply(call, unpack(results, 1, results.n))
            end
            "#,
        )
        .set_name("=[rook] Remote")
        .call(std)?;
    lua.set_named_registry_value("rook.remote_runner", runner)?;
    Ok(())
}
