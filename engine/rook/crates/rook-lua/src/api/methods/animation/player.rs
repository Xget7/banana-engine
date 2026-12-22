use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("AnimationPlayer", "GetParameter") => get_parameter,
        ("AnimationPlayer", "SetParameter") => set_parameter,
        _ => return None,
    })
}

fn unavailable(method: &str) -> ApiResult<Outcome> {
    Err(ScriptError(format!(
        "AnimationPlayer:{method} is not available yet!"
    )))
}

fn get_parameter(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.string(0)?;
    unavailable("GetParameter")
}

fn set_parameter(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.string(0)?;
    unavailable("SetParameter")
}
