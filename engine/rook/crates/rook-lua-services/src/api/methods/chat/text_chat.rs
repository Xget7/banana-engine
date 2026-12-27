use mlua::{Function, Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;

use crate::api::instance::push_instance;
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::{Args, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::types::enums::enum_item;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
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

fn bubble_target(lua: &Lua, target: InstanceId) -> ApiResult<()> {
    let refusal = with_world(lua, |w| {
        let part = w.dom.is_a(target, "BasePart");
        if !part && !w.dom.is_a(target, "Model") {
            return Some("partOrCharacter must be a Part or a Character");
        }
        let legal = part
            || w.dom
                .children(target)
                .iter()
                .any(|&child| w.dom.is_a(child, "Humanoid"));
        if !legal {
            return Some("partOrCharacter is not a legal character");
        }
        let inside = w
            .dom
            .find_service("Workspace")
            .is_some_and(|workspace| w.dom.is_ancestor_of(workspace, target));
        (!inside).then_some("partOrCharacter must be in the Workspace")
    });
    refusal.map_or(Ok(()), |why| Err(ScriptError(why.into())))
}

fn user_id(a: &Args, i: usize) -> ApiResult<i64> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        v => number_of(v)
            .map(|n| n as i64)
            .ok_or_else(|| a.cast_error(i, "User")),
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

fn can_users_direct_chat(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let requester = user_id(a, 0)?;
    let requested = user_ids(a, 1)?;
    if requested.is_empty() {
        return Err(ScriptError("At least one user ID must be provided".into()));
    }
    if player_with_id(lua, requester).is_none() {
        return Err(ScriptError(format!(
            "TextChatService:CanUsersDirectChatAsync: user {requester} is not in this server"
        )));
    }
    if with_world(lua, |w| w.chat_permissions.is_none()) {
        return Err(ScriptError(
            "CanUsersDirectChatAsync: offline chat permission lookup unavailable".into(),
        ));
    }
    let eligible = requested
        .into_iter()
        .filter(|&id| {
            player_with_id(lua, id).is_some()
                && with_world(lua, |w| {
                    w.chat_permissions.as_ref().is_some_and(|p| {
                        p.allows(requester, id) && p.direct.contains(&(requester, id))
                    })
                })
        })
        .collect::<Vec<_>>();
    Outcome::ret(lua, eligible)
}

fn get_chat_groups(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    match a.get(0) {
        LuaValue::Nil => return Err(a.missing(0)),
        LuaValue::Table(_) => a.instances(0)?,
        _ => return Err(ScriptError("Unable to cast value to Objects".into())),
    };
    Err(ScriptError(
        "TextChatService:GetChatGroupsAsync is disabled.".into(),
    ))
}

fn display_bubble(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let adornee = a.instance(0)?;
    let text = a.string(1)?;
    bubble_target(lua, adornee)?;
    if text.is_empty() {
        return Err(ScriptError("message must be non-empty".into()));
    }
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
    let (placed, requested) = with_world(lua, |w| {
        let placed = w
            .dom
            .find_service("TextChatService")
            .is_some_and(|chat| w.dom.is_ancestor_of(chat, this));
        (placed, w.direct_chat_requests.contains_key(&this))
    });
    if requested {
        return Err(ScriptError(
            "TextChannel:SetDirectChatRequester: Cannot setDirectChatRequest when it is already present"
                .into(),
        ));
    }
    let Some(requester) = requester else {
        return Err(ScriptError(
            "TextChannel:SetDirectChatRequester: Player object must not be nil".into(),
        ));
    };
    if placed {
        require_server(lua, "TextChannel:SetDirectChatRequester")?;
    }
    with_world(lua, |w| w.direct_chat_requests.insert(this, requester));
    Outcome::ret(lua, ())
}
