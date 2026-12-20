//! Instance:QueryDescendants, backed by the selector grammar in
//! `crate::styles::query`.

use crate::api::methods::{RawMethod, ret_instances};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};
use rook_dom::InstanceId;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Instance", "QueryDescendants") => query_descendants,
        _ => return None,
    })
}

fn query_descendants(lua: &mlua::Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let selector = a.string(0)?;
    let found = crate::styles::query::query_descendants(lua, this, &selector)?;
    ret_instances(lua, &found)
}
