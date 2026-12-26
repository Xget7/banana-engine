use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    ((owner, name) == ("PluginGui", "BindToClose")).then_some(bind_to_close)
}

fn bind_to_close(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    Outcome::ret(lua, ())
}
