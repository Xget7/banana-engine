use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::offline::{Side, require_side};
use crate::api::methods::{RawMethod, nil};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "StudioTestService" {
        return None;
    }
    Some(match name {
        "AddPlayers" => add_players,
        "CanLeaveTest" => can_leave_test,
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

fn end_test(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.is_empty() {
        return Err(a.missing(0));
    }
    no_session(
        lua,
        Side::Server,
        "StudioTestService:EndTest",
        "a running Studio test session",
    )
}

const LEAVE_OUTSIDE_CLIENT: &str = "CanLeaveTest/LeaveTest: can only be called from the client DataModel of a running Studio test session";

fn client_only(lua: &Lua) -> ApiResult<()> {
    if with_world(lua, |w| w.is_client) {
        return Ok(());
    }
    Err(ScriptError(LEAVE_OUTSIDE_CLIENT.into()))
}

fn can_leave_test(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    client_only(lua)?;
    Outcome::ret(lua, false)
}

fn leave_test(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    client_only(lua)?;
    no_session(
        lua,
        Side::Client,
        "StudioTestService:LeaveTest",
        "an active multiplayer test",
    )
}
