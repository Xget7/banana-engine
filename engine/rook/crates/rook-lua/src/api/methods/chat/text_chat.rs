use mlua::{Function, Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;

use crate::api::instance::push_instance;
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::{Args, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::types::enums::enum_item;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("TextChatService", "CanUsersDirectChatAsync") => can_users_direct_chat,
        ("TextChatService", "GetChatGroupsAsync") => get_chat_groups,
        ("TextChatService", "DisplayBubble") => display_bubble,
        ("TextChannel", "SetDirectChatRequester") => set_direct_chat_requester,
        _ => return None,
    })
}

fn is_client(lua: &Lua) -> bool {
    with_world(lua, |w| w.is_client)
}

fn require_server(lua: &Lua, member: &str) -> ApiResult<()> {
    if is_client(lua) {
        return Err(ScriptError(format!(
            "{member} can only be called on the server"
        )));
    }
    Ok(())
}

fn require_client(lua: &Lua, member: &str) -> ApiResult<()> {
    if !is_client(lua) {
        return Err(ScriptError(format!(
            "{member} can only be called on the client"
        )));
    }
    Ok(())
}

fn user_id(a: &Args, i: usize) -> ApiResult<i64> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        v => number_of(v)
            .map(|n| n as i64)
            .ok_or_else(|| a.cast_error(i, "int64")),
    }
}

fn user_ids(a: &Args, i: usize) -> ApiResult<Vec<i64>> {
    let LuaValue::Table(t) = a.get(i) else {
        return Err(a.cast_error(i, "Array"));
    };
    let mut ids = Vec::new();
    for v in t.clone().sequence_values::<LuaValue>() {
        let v = v?;
        ids.push(
            number_of(&v)
                .map(|n| n as i64)
                .ok_or_else(|| cast_error(&v, "int64"))?,
        );
    }
    if ids.is_empty() && !t.is_empty() {
        return Err(cast_error(a.get(i), "Array"));
    }
    Ok(ids)
}

fn player_with_id(lua: &Lua, user_id: i64) -> Option<InstanceId> {
    with_world(lua, |w| {
        let players = w.dom.find_service("Players")?;
        w.dom
            .children(players)
            .iter()
            .copied()
            .find(|&id| w.dom.number_property(id, "UserId").map(|n| n as i64) == Some(user_id))
    })
}

fn source_for(lua: &Lua, channel: InstanceId, user_id: i64) -> Option<InstanceId> {
    with_world(lua, |w| {
        w.dom.children(channel).iter().copied().find(|&id| {
            w.dom.is_a(id, "TextSource")
                && w.dom.number_property(id, "UserId").map(|n| n as i64) == Some(user_id)
        })
    })
}

fn set(lua: &Lua, id: InstanceId, name: &str, value: LuaValue) -> ApiResult<()> {
    let std: Table = lua.named_registry_value("rook.std")?;
    let setter: Function = std.get("set_internal")?;
    setter
        .call::<()>((push_instance(lua, id)?, name, value))
        .map_err(ScriptError::from)
}

fn message_id(lua: &Lua) -> mlua::Result<String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let math: Table = lua.globals().get("math")?;
    let random: Function = math.get("random")?;
    let first: i64 = random.call((0, 0x7fff_ffff))?;
    Ok(format!("{first:08x}-{n:04x}"))
}

fn create_source(lua: &Lua, channel: InstanceId, player: InstanceId) -> ApiResult<InstanceId> {
    let user_id = with_world(lua, |w| {
        w.dom.number_property(player, "UserId").unwrap_or(0.0) as i64
    });
    let display = with_world(lua, |w| {
        w.dom
            .string_property(player, "DisplayName")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| w.dom.name(player).to_owned())
    });
    let source = with_world(lua, |w| w.dom.create_by_name("TextSource"))?;
    crate::api::methods::mutate(lua, |w| {
        w.dom.set_name(source, display)?;
        w.dom
            .set_property_by_name(source, "UserId", Value::Int64(user_id))?;
        w.dom
            .set_property_by_name(source, "CanSend", Value::Bool(true))?;
        w.dom.set_parent(source, Some(channel))
    })?;
    Ok(source)
}

fn can_users_direct_chat(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let requester = user_id(a, 0)?;
    let requested = user_ids(a, 1)?;
    require_server(lua, "TextChatService:CanUsersDirectChatAsync")?;
    if player_with_id(lua, requester).is_none() {
        return Err(ScriptError(format!(
            "TextChatService:CanUsersDirectChatAsync: user {requester} is not in this server"
        )));
    }
    let eligible = requested
        .into_iter()
        .filter(|&id| player_with_id(lua, id).is_some())
        .collect::<Vec<_>>();
    Outcome::ret(lua, eligible)
}

fn get_chat_groups(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.instances(0)?;
    require_server(lua, "TextChatService:GetChatGroupsAsync")?;
    Err(ScriptError(
        "TextChatService:GetChatGroupsAsync requires Roblox web services and is not available offline"
            .into(),
    ))
}

fn display_bubble(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let adornee = a.instance(0)?;
    let text = a.string(1)?;
    require_client(lua, "TextChatService:DisplayBubble")?;
    let message = with_world(lua, |w| w.dom.create_by_name("TextChatMessage"))?;
    set(
        lua,
        message,
        "Text",
        LuaValue::String(lua.create_string(&text)?),
    )?;
    set(
        lua,
        message,
        "MessageId",
        LuaValue::String(lua.create_string(message_id(lua)?)?),
    )?;
    set(
        lua,
        message,
        "PrefixText",
        LuaValue::String(lua.create_string("")?),
    )?;
    set(
        lua,
        message,
        "Metadata",
        LuaValue::String(lua.create_string("")?),
    )?;
    set(
        lua,
        message,
        "Status",
        enum_item(lua, "TextChatMessageStatus", 2)?,
    )?;
    let now: LuaValue = lua
        .globals()
        .get::<Table>("DateTime")?
        .get::<Function>("now")?
        .call(())?;
    set(lua, message, "Timestamp", now)?;
    if let Some(callback) =
        crate::api::methods::instances::bindables::get_callback(lua, this, "OnBubbleAdded")?
    {
        callback.call::<()>((push_instance(lua, message)?, push_instance(lua, adornee)?))?;
    }
    let args = [
        LuaValue::UserData(push_instance(lua, adornee)?),
        LuaValue::UserData(push_instance(lua, message)?),
    ];
    fire(lua, &SignalKey::event(this, "BubbleDisplayed"), &args);
    Outcome::ret(lua, ())
}

fn set_direct_chat_requester(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let requester = a.object_of(lua, 0, "Player")?;
    require_server(lua, "TextChannel:SetDirectChatRequester")?;
    let Some(requester) = requester else {
        return Err(ScriptError(
            "Parameter 1 must be Player in SetDirectChatRequester.".into(),
        ));
    };
    let requester_id = with_world(lua, |w| {
        w.dom.number_property(requester, "UserId").unwrap_or(0.0) as i64
    });
    let (parented, has_source) = with_world(lua, |w| {
        (
            w.dom
                .parent(this)
                .is_some_and(|p| w.dom.is_a(p, "TextChatService")),
            w.dom
                .children(this)
                .iter()
                .any(|&id| w.dom.is_a(id, "TextSource")),
        )
    });
    if parented
        && !has_source
        && source_for(lua, this, requester_id).is_none()
        && let Some(player) = player_with_id(lua, requester_id)
    {
        create_source(lua, this, player)?;
    }
    set(
        lua,
        this,
        "DirectChatRequester",
        LuaValue::UserData(push_instance(lua, requester)?),
    )?;
    Outcome::ret(lua, ())
}
