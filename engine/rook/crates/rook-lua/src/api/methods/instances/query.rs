//! Instance:QueryDescendants, backed by the selector grammar in
//! `crate::styles::query`.

use crate::api::methods::{RawMethod, ret_instances};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::errors::luau_argument_error;
use crate::runtime::ctx::{ApiResult, Outcome};
use mlua::Value as LuaValue;
use rook_dom::InstanceId;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Instance", "QueryDescendants") => query_descendants,
        _ => return None,
    })
}

fn query_descendants(lua: &mlua::Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let selector = match a.get(0) {
        LuaValue::String(_) | LuaValue::Integer(_) | LuaValue::Number(_) => a.string(0)?,
        v => {
            let got = (!a.is_empty()).then_some(v);
            return Err(luau_argument_error(lua, 2, "string", got));
        }
    };
    let found = crate::styles::query::query_descendants(lua, this, &selector)?;
    ret_instances(lua, &found)
}
