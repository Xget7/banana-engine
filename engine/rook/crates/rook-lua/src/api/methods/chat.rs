//! The legacy Chat service's scriptable members: the `Chatted` event, the
//! callback hooks the Luau chat system uses, bubble chat settings and the
//! deprecated per-player filter (docs/behavior/gui/chat-api.md, Creator Hub
//! snapshot 2026-12-18).
//!
//! Callbacks and bubble settings live in this Lua state's registry only.
//! Server and client DataModels have separate states, so nothing registered
//! on one side reaches the other. `Chat:Chat` fires `Chatted` locally; the
//! documented server-to-client replication of that event has no transport
//! here.

use mlua::{Lua, MultiValue, Table, Value as LuaValue};
use rook_dom::InstanceId;

mod text_chat;

use super::RawMethod;
use crate::api::instance::push_instance;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::types::enums::enum_item;

/// This Lua state's chat state: a `callbacks` table by `ChatCallbackType`
/// value and the last `bubble` settings table.
const STATE: &str = "rook.chat";

fn state(lua: &Lua) -> mlua::Result<Table> {
    if let LuaValue::Table(state) = lua.named_registry_value::<LuaValue>(STATE)? {
        return Ok(state);
    }
    let state = lua.create_table()?;
    state.set("callbacks", lua.create_table()?)?;
    lua.set_named_registry_value(STATE, state.clone())?;
    Ok(state)
}

fn is_client(lua: &Lua) -> bool {
    with_world(lua, |w| w.is_client)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if let Some(f) = text_chat::native(owner, name) {
        return Some(f);
    }
    Some(match (owner, name) {
        ("Chat", "Chat") => chat,
        ("Chat", "RegisterChatCallback") => register_callback,
        ("Chat", "InvokeChatCallback") => invoke_callback,
        ("Chat", "SetBubbleChatSettings") => set_bubble_settings,
        ("Chat", "FilterStringForPlayerAsync") => filter_for_player,
        _ => return None,
    })
}

/// `Chat:Chat(partOrCharacter, message, color)` fires `Chatted` with the
/// same values, `color` defaulting to `Blue`.
fn chat(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let part = a.instance(0)?;
    let message = a.string(1)?;
    let color = match a.get(2) {
        LuaValue::Nil => 0,
        value => crate::types::enums::item_value(lua, value, "ChatColor")
            .ok_or_else(|| a.cast_error(2, "ChatColor"))?,
    };
    let args = [
        LuaValue::UserData(push_instance(lua, part)?),
        LuaValue::String(lua.create_string(&message)?),
        enum_item(lua, "ChatColor", color)?,
    ];
    fire(lua, &SignalKey::event(this, "Chatted"), &args);
    Outcome::ret(lua, ())
}

/// The callback's documented side: the three client hooks run only on a
/// client and `OnServerReceivingMessage` only on a server.
fn callback_side(name: &str) -> Option<&'static str> {
    match name {
        "OnCreatingChatWindow" | "OnClientSendingMessage" | "OnClientFormattingMessage" => {
            Some("client")
        }
        "OnServerReceivingMessage" => Some("server"),
        _ => None,
    }
}

fn callback_name(value: u32) -> Option<&'static str> {
    rook_reflection::database()
        .enum_by_name("ChatCallbackType")?
        .item_name(value)
}

/// `Chat:RegisterChatCallback(callbackType, callbackFunction)` keeps the
/// function for `InvokeChatCallback`, replacing an earlier one of the same
/// type. Registering a callback on the wrong side raises.
fn register_callback(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let kind = a.enum_value(lua, 0, "ChatCallbackType")?;
    let function = a.function(1)?;
    let name = callback_name(kind).unwrap_or("this callback");
    match (callback_side(name), is_client(lua)) {
        (Some("client"), false) => {
            return Err(ScriptError(
                "Chat client callbacks can only be set from a local script.".into(),
            ));
        }
        (Some("server"), true) => {
            return Err(ScriptError(format!(
                "Chat:RegisterChatCallback: {name} can only be registered on the server"
            )));
        }
        _ => {}
    }
    let callbacks: Table = state(lua)?.get("callbacks")?;
    callbacks.set(kind, function)?;
    Outcome::ret(lua, ())
}

/// `Chat:InvokeChatCallback(callbackType, ...)` calls the registered
/// function with the remaining arguments and returns its results. With
/// nothing registered it returns nothing.
fn invoke_callback(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let kind = a.enum_value(lua, 0, "ChatCallbackType")?;
    let callbacks: Table = state(lua)?.get("callbacks")?;
    let function = match callbacks.raw_get::<LuaValue>(kind)? {
        LuaValue::Function(function) => function,
        _ => return Outcome::ret(lua, ()),
    };
    Ok(Outcome::Call(function, MultiValue::from_vec(a.rest(1))))
}

/// `Chat:SetBubbleChatSettings(settings)` is client-only and keeps a copy
/// of a table, ignoring any other value. No bubble renderer reads it yet, so it changes nothing a
/// script can see.
fn set_bubble_settings(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.get(0).is_nil() {
        return Err(a.missing(0));
    }
    if !is_client(lua) {
        return Err(ScriptError(
            "SetBubbleChatSettings can only be called from the client".into(),
        ));
    }
    let LuaValue::Table(settings) = a.get(0) else {
        return Outcome::ret(lua, ());
    };
    let copy = lua.create_table()?;
    for pair in settings.pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair?;
        copy.set(key, value)?;
    }
    state(lua)?.set("bubble", copy)?;
    Outcome::ret(lua, ())
}

/// `Chat:FilterStringForPlayerAsync(text, player)` is deprecated and
/// server-only. Text filtering is a Roblox service with no public API, so
/// with no configured endpoint the text comes back unchanged, as
/// `FilterStringAsync` does: a local session has no one to filter for.
fn filter_for_player(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let text = a.string(0)?;
    let player = a.instance(1)?;
    if !with_world(lua, |w| w.dom.is_a(player, "Player")) {
        return Err(ScriptError(
            "Argument 2 is invalid: expected 'Player' instance type".into(),
        ));
    }
    if is_client(lua) {
        return Err(ScriptError(
            "Chat:FilterStringForPlayerAsync can only be called on the server".into(),
        ));
    }
    let user = with_world(lua, |w| w.dom.number_property(player, "UserId")).unwrap_or(0.0) as i64;
    let Some(url) = super::web::requests::url(lua, "textfilter", "/v1/filter-text") else {
        return Outcome::ret(lua, text);
    };
    let body = serde_json::json!({ "text": text, "userId": user, "context": "PrivateChat" });
    super::web::requests::call(
        lua,
        super::web::requests::WebRequest::post_json(url, &body),
        Box::new(|lua, reply| {
            let json = super::web::requests::json(reply)?;
            let filtered = json["chat"].as_str().ok_or("no chat in the answer")?;
            mlua::IntoLuaMulti::into_lua_multi(filtered.to_owned(), lua).map_err(|e| e.to_string())
        }),
    )
}
