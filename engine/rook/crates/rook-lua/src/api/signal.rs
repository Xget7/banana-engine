use crate::runtime::signal::{ConnectionId, SignalKey, SignalKind};
use mlua::{Function, Lua, MultiValue, Table, UserData, UserDataFields, Value as LuaValue};
use rook_dom::InstanceId;

use crate::api::instance::on_other_side;
use crate::runtime::ctx::args::{Args, type_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, with_world};
use crate::runtime::world::{Handler, Job};

#[derive(Debug, Clone)]
pub(crate) struct LSignal {
    pub(crate) instance: InstanceId,
    pub(crate) kind: SignalKind,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct LConnection(pub(crate) ConnectionId);

impl LSignal {
    fn key(&self) -> SignalKey {
        SignalKey {
            instance: self.instance,
            kind: self.kind.clone(),
        }
    }

    fn name(&self) -> String {
        match &self.kind {
            SignalKind::Event(n) => (*n).to_owned(),
            SignalKind::Property(_) => "PropertyChangedSignal".to_owned(),
            SignalKind::StyledProperty(_) => "StyledPropertyChangedSignal".to_owned(),
            SignalKind::Attribute(name) => format!("{name}AttributeChanged"),
            SignalKind::Tag { tag, added: true } => format!("{tag}InstanceAdded"),
            SignalKind::Tag { tag, added: false } => format!("{tag}InstanceRemoved"),
            SignalKind::Marker(n) if n.starts_with("config.changed:") => {
                "KeyframeMarkerReached".to_owned()
            }
            SignalKind::Marker(n) => format!("{n}Reached"),
            SignalKind::ContentFetchStatus(_) => "AssetFetchStatusChanged".to_owned(),
            SignalKind::RunBinding => "RunServiceBinding".to_owned(),
            SignalKind::ActorBinding => "ActorMessageBinding".to_owned(),
            SignalKind::Locked(name) => (*name).to_owned(),
        }
    }
}

impl UserData for LSignal {
    fn add_methods<M: mlua::UserDataMethods<Self>>(m: &mut M) {
        // Two reads of one signal are equal (conformance case
        // `signals/tag_signals`).
        m.add_meta_method(
            mlua::MetaMethod::Eq,
            |_, a, b: mlua::UserDataRef<LSignal>| Ok(a.key() == b.key()),
        );
    }

    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "RBXScriptSignal");
        f.add_meta_field_with("__index", |lua| {
            lua.named_registry_value::<Function>("rook.signal.index")
        });
        f.add_meta_field_with("__tostring", |lua| {
            lua.create_function(|_, s: mlua::UserDataRef<LSignal>| {
                Ok(format!("Signal {}", s.name()))
            })
        });
    }
}

impl UserData for LConnection {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "RBXScriptConnection");
        f.add_meta_field_with("__index", |lua| {
            lua.named_registry_value::<Function>("rook.connection.index")
        });
        f.add_meta_field_with("__tostring", |lua| {
            lua.create_function(|_, ()| Ok("Connection"))
        });
    }
}

fn this_signal(args: &mut Vec<LuaValue>, name: &str) -> ApiResult<LSignal> {
    let sig = match args.first() {
        Some(LuaValue::UserData(u)) => u.borrow::<LSignal>().ok().map(|s| s.clone()),
        _ => None,
    };
    let sig = sig.ok_or_else(|| {
        ScriptError(match args.first() {
            Some(other) => format!(
                "invalid argument #1 to '{name}' (RBXScriptSignal expected, got {})",
                type_name(other)
            ),
            None => format!("Expected ':' not '.' calling member function {name}"),
        })
    })?;
    args.remove(0);
    Ok(sig)
}

/// Whether the calling script is under an Actor.
pub(crate) fn from_actor(lua: &Lua) -> bool {
    crate::api::scripts::calling_script(lua).is_some_and(|script| {
        with_world(lua, |w| {
            w.dom
                .ancestors(script)
                .any(|ancestor| w.dom.class_name(ancestor) == "Actor")
        })
    })
}

fn check_side(lua: &Lua, signal: &LSignal) -> ApiResult<()> {
    if let SignalKind::Event(
        event @ ("RenderStepped"
        | "DeviceAccelerationChanged"
        | "DeviceGravityChanged"
        | "DeviceRotationChanged"),
    ) = signal.kind
        && !with_world(lua, |w| w.is_client)
    {
        return Err(ScriptError(format!(
            "{event} event can only be used from local scripts"
        )));
    }
    let other_side = |client| on_other_side(lua, signal.instance, client);
    match signal.kind {
        SignalKind::Event("OnClientEvent") if other_side(true) => Err(ScriptError(
            "OnClientEvent can only be used on the client".into(),
        )),
        SignalKind::Event("OnServerEvent") if other_side(false) => Err(ScriptError(
            "OnServerEvent can only be used on the server".into(),
        )),
        SignalKind::Event("Misprediction")
            if !crate::api::methods::script_context::may_use_capability(lua) =>
        {
            Err(ScriptError(
                "The current thread cannot connect 'Misprediction' (lacking capability PluginOrOpenCloud)"
                    .into(),
            ))
        }
        SignalKind::Locked(event) => Err(ScriptError(format!(
            "The current thread cannot connect '{event}' (lacking capability Plugin)"
        ))),
        _ => Ok(()),
    }
}

fn connect(lua: &Lua, args: MultiValue, name: &'static str, once: bool) -> ApiResult<Outcome> {
    let mut v = args.into_vec();
    let sig = this_signal(&mut v, name)?;
    if name == "ConnectParallel" && !from_actor(lua) {
        return Err(ScriptError(
            "Event.ConnectParallel: The calling script must be rooted under an Actor.".into(),
        ));
    }
    check_side(lua, &sig)?;
    if matches!(sig.kind, SignalKind::Event("TagAdded" | "TagRemoved")) {
        with_world(lua, |w| {
            let heard = ["TagAdded", "TagRemoved"].iter().any(|name| {
                w.signals
                    .has_connections(&SignalKey::event(sig.instance, name))
            });
            if !heard {
                w.present_tags = w.dom.all_tags().into_iter().collect();
            }
        });
    }
    let func = match v.first() {
        None | Some(LuaValue::Nil | LuaValue::Integer(_) | LuaValue::Number(_)) => lua
            .create_function(|_, _: MultiValue| Ok(()))
            .map_err(|e| ScriptError(crate::runtime::ctx::lua_error_message(&e)))?,
        _ => Args::new(MultiValue::from_vec(v), name)
            .function(0)
            .map_err(|_| {
                ScriptError("Attempt to connect failed: Passed value is not a function".into())
            })?,
    };
    let id = with_world(lua, |w| {
        w.signals
            .connect_in(&w.dom, sig.key(), Handler::Call(func), once)
    });
    if matches!(
        sig.kind,
        SignalKind::Event("OnClientEvent" | "OnServerEvent")
    ) {
        deliver_queued(lua, &sig);
    }
    Outcome::ret(lua, LConnection(id))
}

fn deliver_queued(lua: &Lua, signal: &LSignal) {
    let Some(queued) = with_world(lua, |w| w.queued_events.clone()) else {
        return;
    };
    let next = || queued.lock().ok()?.take(signal.instance);
    while let Some((player, args)) = next() {
        if let Some(values) = crate::calls::remotes::event_values(lua, player, &args) {
            crate::runtime::threads::fire(lua, &signal.key(), &values);
        }
    }
}

fn wait(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let mut v = args.into_vec();
    let sig = this_signal(&mut v, "Wait")?;
    check_side(lua, &sig)?;
    let thread = lua.current_thread();
    with_world(lua, |w| {
        w.signals
            .connect_in(&w.dom, sig.key(), Handler::Resume(thread), true)
    });
    Ok(Outcome::Yield)
}

fn disconnect(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let conn = match args.into_vec().first() {
        Some(LuaValue::UserData(u)) => u.borrow::<LConnection>().ok().map(|c| *c),
        _ => None,
    }
    .ok_or_else(|| ScriptError("Expected ':' not '.' calling member function Disconnect".into()))?;
    with_world(lua, |w| {
        w.signals.disconnect(conn.0);
        w.actors.forget_connection(conn.0);
        w.drag_detectors.forget_connection(conn.0);
        w.world_drags.forget_connection(conn.0);
        // Deferred mode: disconnecting drops pending invocations
        // (Confirmed: creator-docs "Deferred events"), which are only
        // ever deferred (`threads::fire`).
        w.scheduler.cancel_deferred(|j| {
            matches!(
                j,
                Job::Fire { connection, .. }
                    if *connection == conn.0
            )
        });
    });
    Outcome::ret(lua, ())
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let methods = lua.create_table()?;
    for (name, once) in [("Connect", false), ("connect", false), ("Once", true)] {
        methods.set(
            name,
            api_fn(lua, move |lua, a| connect(lua, a, name, once))?,
        )?;
    }
    // Rook runs everything on one thread, so ConnectParallel is Connect
    // from a script under an Actor.
    methods.set(
        "ConnectParallel",
        api_fn(lua, |lua, a| connect(lua, a, "ConnectParallel", false))?,
    )?;
    let wait_fn = api_fn(lua, wait)?;
    methods.set("Wait", wait_fn.clone())?;
    methods.set("wait", wait_fn)?;
    let index = index_fn(lua, methods, "RBXScriptSignal")?;
    lua.set_named_registry_value("rook.signal.index", index)?;

    let conn_methods = lua.create_table()?;
    let disconnect_fn = api_fn(lua, disconnect)?;
    conn_methods.set("Disconnect", disconnect_fn.clone())?;
    conn_methods.set("disconnect", disconnect_fn)?;
    let conn_index = api_fn(lua, move |lua, args| {
        let v = args.into_vec();
        let key = match v.get(1) {
            Some(LuaValue::String(s)) => s.to_string_lossy(),
            _ => String::new(),
        };
        if key == "Connected" || key == "connected" {
            let conn = match v.first() {
                Some(LuaValue::UserData(u)) => u.borrow::<LConnection>().ok().map(|c| *c),
                _ => None,
            };
            let connected = conn.is_some_and(|c| with_world(lua, |w| w.signals.is_connected(c.0)));
            return Outcome::ret(lua, connected);
        }
        match conn_methods.raw_get::<Option<Function>>(key.as_str())? {
            Some(f) => Outcome::ret(lua, f),
            None => Err(ScriptError(format!(
                "{key} is not a valid member of RBXScriptConnection"
            ))),
        }
    })?;
    lua.set_named_registry_value("rook.connection.index", conn_index)?;
    Ok(())
}

fn index_fn(lua: &Lua, methods: Table, type_name: &'static str) -> mlua::Result<Function> {
    api_fn(lua, move |lua, args| {
        let v = args.into_vec();
        let key = match v.get(1) {
            Some(LuaValue::String(s)) => s.to_string_lossy(),
            _ => String::new(),
        };
        match methods.raw_get::<Option<Function>>(key.as_str())? {
            Some(f) => Outcome::ret(lua, f),
            None => Err(ScriptError(format!(
                "{key} is not a valid member of {type_name}"
            ))),
        }
    })
}
