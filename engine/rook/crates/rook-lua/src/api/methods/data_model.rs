//! DataModel's deprecated compatibility members (`GetMessage`,
//! `GetRemoteBuildMode`, `IsGearTypeAllowed`, `SavePlace`). The pinned 0.744
//! reflection database lists them with their eventual return shapes; the
//! Creator Hub pages mark them deprecated and non-functional, so they keep
//! their documented neutral results while still validating enum arguments.

use mlua::{Lua, Value as LuaValue};

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};

fn get_message(lua: &Lua, _: rook_dom::InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, "")
}

fn get_remote_build_mode(lua: &Lua, _: rook_dom::InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, false)
}

fn is_gear_type_allowed(lua: &Lua, _: rook_dom::InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.enum_value(lua, 0, "GearType")?;
    Outcome::ret(lua, false)
}

fn save_place(lua: &Lua, _: rook_dom::InstanceId, a: &Args) -> ApiResult<Outcome> {
    match a.get(0) {
        LuaValue::Nil => {}
        _ => {
            a.enum_value(lua, 0, "SaveFilter")?;
        }
    }
    // Saving needs the place's save API enabled, which Rook's local
    // DataModel never offers.
    Outcome::ret(lua, false)
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("DataModel", "GetMessage") => get_message,
        ("DataModel", "GetRemoteBuildMode") => get_remote_build_mode,
        ("DataModel", "IsGearTypeAllowed") => is_gear_type_allowed,
        ("DataModel", "SavePlace") => save_place,
        _ => return None,
    })
}
