use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::{Args, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError};

fn debug_applied(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !number_of(a.get(0)).is_some_and(f64::is_finite) {
        return Err(a.cast_error(0, "int"));
    }
    Err(ScriptError(
        "Querying applied forces is not currently supported.".into(),
    ))
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    match (owner, name) {
        ("Constraint", "GetDebugAppliedForce" | "GetDebugAppliedTorque") => Some(debug_applied),
        _ => None,
    }
}
