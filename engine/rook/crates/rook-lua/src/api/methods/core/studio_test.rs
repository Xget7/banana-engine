use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::offline::{Side, require_side};
use crate::api::methods::{RawMethod, false_, nil};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "StudioTestService" {
        return None;
    }
    Some(match name {
        "AddPlayers" => add_players,
        "CanLeaveTest" => false_,
        "EndTest" => end_test,
        "GetTestArgs" => nil,
        "LeaveTest" => leave_test,
        _ => return None,
    })
}

fn no_session(lua: &Lua, side: Side, member: &str, session: &str) -> ApiResult<Outcome> {
    require_side(lua, side, member)?;
    Err(ScriptError(format!(
        "{member} needs {session}, and Rook runs none"
    )))
}

fn add_players(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.number(0)?;
    no_session(
        lua,
        Side::Server,
        "StudioTestService:AddPlayers",
        "an active multiplayer test",
    )
}

fn end_test(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    no_session(
        lua,
        Side::Server,
        "StudioTestService:EndTest",
        "a running Studio test session",
    )
}

fn leave_test(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    no_session(
        lua,
        Side::Client,
        "StudioTestService:LeaveTest",
        "an active multiplayer test",
    )
}
