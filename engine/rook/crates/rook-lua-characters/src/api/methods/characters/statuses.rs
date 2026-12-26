use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;

use super::{ApiResult, Args, Outcome, RawMethod};
use crate::types::enums::item_name;

pub(super) fn native(name: &str) -> Option<RawMethod> {
    Some(match name {
        "GetStatuses" => |lua, _, _| Outcome::ret(lua, lua.create_table()?),
        "AddStatus" | "HasStatus" | "RemoveStatus" => status,
        "AddCustomStatus" | "HasCustomStatus" | "RemoveCustomStatus" => custom_status,
        _ => return None,
    })
}

fn status(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let accepted = matches!(a.get(0), LuaValue::Nil | LuaValue::String(_))
        || item_name(lua, a.get(0), "Status").is_some();
    if !accepted {
        return Err(a.cast_error(0, "Status"));
    }
    Outcome::ret(lua, false)
}

fn custom_status(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.string(0)?;
    Outcome::ret(lua, false)
}
