use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::{RawMethod, offline};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};

pub(super) fn native(name: &str) -> Option<RawMethod> {
    matches!(
        name,
        "GetFriendsInServerAsync"
            | "GetFriendsInUniverseAsync"
            | "GetFriendsOnline"
            | "GetFriendsOnlineAsync"
            | "GetFriendsWhoPlayedAsync"
            | "IsBestFriendsWith"
            | "PromptAgeCheck"
    )
    .then_some(refuse as RawMethod)
}

fn refuse(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    if crate::api::scripts::caller_is_core(lua) {
        return Outcome::ret(lua, ());
    }
    let (owner, name) = a.member();
    Err(offline::unavailable(&format!("{owner}:{name}")))
}
