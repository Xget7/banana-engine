use mlua::Lua;
use rook_dom::InstanceId;

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};

pub(super) fn rebalance(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, ())
}
