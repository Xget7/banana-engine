//! TextChatService: channels' members and the messages between server and
//! clients, written in `luau/text_chat.luau`. Messages travel as remote
//! firings of TextChatService itself, which `Runtime::deliver_event` hands
//! to that file instead of to scripts. See docs/behavior/gui/chat.md.

use mlua::{Lua, MultiValue, Table, Value as LuaValue};
use rook_dom::InstanceId;

use super::RawMethod;
use crate::api::methods::dom_queries::players_of;
use crate::api::methods::ret_instance;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, with_world};
use crate::{RemoteKind, RemoteMessage, pack};

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("TextChatService" | "Chat", "CanUserChatAsync") => can_user_chat,
        ("TextChatService" | "Chat", "CanUsersChatAsync") => can_users_chat,
        _ => return None,
    })
}

fn can_user_chat(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user = a.user_id(0)?;
    let other = with_world(lua, |w| {
        let local = w
            .dom
            .find_service("Players")
            .and_then(|players| w.dom.ref_property(players, "LocalPlayer"));
        w.is_client
            && local
                .and_then(|p| w.dom.number_property(p, "UserId"))
                .map(|id| id as i64)
                != Some(user)
    });
    if other {
        return Err(ScriptError(format!(
            "{}: can only query local player",
            a.member().1
        )));
    }
    in_server(lua, a, user)?;
    let allowed = with_world(lua, |w| {
        w.chat_permissions
            .as_ref()
            .map(|p| p.groups.contains_key(&user))
    })
    .ok_or_else(|| unavailable(a))?;
    Outcome::ret(lua, allowed)
}

fn can_users_chat(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user = |i| match a.member().0 {
        "Chat" => a.number(i).map(|n| n as i64),
        _ => a.user_id(i),
    };
    let to = user(1)?;
    let from = user(0)?;
    if with_world(lua, |w| w.is_client) {
        let (class, member) = a.member();
        return Err(ScriptError(format!(
            "{class}:{member} can only be called on the server"
        )));
    }
    in_server(lua, a, from)?;
    in_server(lua, a, to)?;
    let allowed = with_world(lua, |w| {
        w.chat_permissions.as_ref().map(|p| p.allows(from, to))
    })
    .ok_or_else(|| unavailable(a))?;
    Outcome::ret(lua, allowed)
}

fn unavailable(a: &Args) -> ScriptError {
    ScriptError(format!(
        "{}: offline chat permission lookup unavailable",
        a.member().1
    ))
}

fn in_server(lua: &Lua, a: &Args, user: i64) -> ApiResult<()> {
    let present = with_world(lua, |w| {
        w.dom.find_service("Players").is_some_and(|players| {
            players_of(w, players)
                .into_iter()
                .any(|p| w.dom.number_property(p, "UserId").map(|id| id as i64) == Some(user))
        })
    });
    if present {
        return Ok(());
    }
    Err(ScriptError(format!(
        "{}: the user is not in this server",
        a.member().1
    )))
}

pub(crate) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    Some(match (owner, name) {
        ("Players", "Chat") => {
            "local c = (...).text_chat return function(self, text) return c.playersChat(text) end"
        }
        ("TextChannel", "SendAsync") => {
            "local c = (...).text_chat return function(self, text, metadata) return c.sendAsync(self, text, metadata) end"
        }
        ("TextChannel", "DisplaySystemMessage") => {
            "local c = (...).text_chat return function(self, text, metadata) return c.displaySystemMessage(self, text, metadata) end"
        }
        ("TextChannel", "AddUserAsync") => {
            "local c = (...).text_chat return function(self, userId) return c.addUserAsync(self, userId) end"
        }
        _ => return None,
    })
}

fn chat_requester(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let channel = Args::new(args, "chat_requester").instance(0)?;
    let requester = with_world(lua, |w| w.direct_chat_requests.get(&channel).copied());
    ret_instance(lua, requester)
}

/// `std.chat_send(to, ...)`: "server" from a client, "all" or a Player
/// from the server.
fn chat_send(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "chat_send");
    let kind = match a.opt_instance(0).ok().flatten() {
        Some(player) => RemoteKind::FireClient { player },
        None if a.string(0)? == "server" => RemoteKind::FireServer,
        None => RemoteKind::FireAllClients,
    };
    let args = pack(lua, &a.rest(1))?;
    with_world(lua, |w| {
        let remote = w.dom.find_service("TextChatService");
        w.push_remote(RemoteMessage { remote, kind, args });
    });
    Outcome::ret(lua, ())
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let std: Table = lua.named_registry_value("rook.std")?;
    std.set("chat_send", api_fn(lua, chat_send)?)?;
    std.set("chat_requester", api_fn(lua, chat_requester)?)?;
    let g = lua.globals();
    for name in ["game", "Enum", "DateTime"] {
        std.set(name, g.get::<LuaValue>(name)?)?;
    }
    let api: Table = lua
        .load(include_str!("../../luau/text_chat.luau"))
        .set_name("=[rook] TextChat")
        .call(std.clone())?;
    std.set("text_chat", api.clone())?;
    // Servers give each joining player the default channels.
    let is_client = with_world(lua, |w| w.is_client);
    if !is_client && let Some(players) = with_world(lua, |w| w.dom.find_service("Players")) {
        let added = crate::api::instance::get_member(lua, players, "PlayerAdded")
            .map_err(|e| mlua::Error::RuntimeError(e.0))?
            .0;
        let connect: mlua::Function = lua
            .load("local event, f = ... event:Connect(f)")
            .set_name("=[rook] TextChat")
            .into_function()?;
        connect.call::<()>((added, api.get::<mlua::Function>("playerAdded")?))?;
    }
    Ok(())
}
