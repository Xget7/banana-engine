use mlua::Lua;
use rook_dom::InstanceId;

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};

pub(super) fn modifier_key_down(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let modifier = a.enum_value(lua, 0, "ModifierKey")?;
    let held = with_world(lua, |w| {
        (w.input.modifiers.get(&this).copied()).unwrap_or_else(|| w.input.held_modifiers())
    });
    Outcome::ret(lua, held & (1 << modifier) != 0)
}
