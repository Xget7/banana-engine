use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;

use crate::api::instance::push_instance;
use crate::runtime::ctx::with_world;
use crate::runtime::log_history::EventContext;
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::MessageType;

pub(super) struct Origin {
    pub(super) source: Option<String>,
    pub(super) script: Option<InstanceId>,
    pub(super) line: i32,
}

pub(super) fn report(lua: &Lua, origin: &Origin, kind: MessageType, text: &str) {
    with_world(lua, |world| {
        world.push_log_from(kind, text.to_owned(), origin.source.clone());
        world
            .history
            .announce(kind, text.to_owned(), EventContext::Missing);
    });
}

fn script_value(lua: &Lua, script: Option<InstanceId>) -> LuaValue {
    script
        .and_then(|id| push_instance(lua, id).ok())
        .map_or(LuaValue::Nil, LuaValue::UserData)
}

fn collect(lua: &Lua, event: &'static str, args: &[LuaValue]) {
    if let Some(id) = with_world(lua, |world| world.dom.find_service("TestService")) {
        fire(lua, &SignalKey::event(id, event), args);
    }
}

pub(super) fn complete(lua: &Lua, origin: &Origin, text: &str) {
    let Ok(message) = lua.create_string(text) else {
        return;
    };
    collect(
        lua,
        "ServerCollectResult",
        &[
            LuaValue::String(message),
            script_value(lua, origin.script),
            LuaValue::Number(f64::from(origin.line)),
        ],
    );
}

pub(super) fn conditional(lua: &Lua, origin: &Origin, condition: bool, text: &str) {
    let Ok(message) = lua.create_string(text) else {
        return;
    };
    collect(
        lua,
        "ServerCollectConditionalResult",
        &[
            LuaValue::Boolean(condition),
            LuaValue::String(message),
            script_value(lua, origin.script),
            LuaValue::Number(f64::from(origin.line)),
        ],
    );
}
