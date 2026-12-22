//! ScrollingFrame's inertial scroll velocity
//! (docs/behavior/gui/scrolling.md#scroll-velocity).

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Vector2;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::types::LVector2;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("ScrollingFrame", "GetScrollVelocity") => get_scroll_velocity,
        ("ScrollingFrame", "ResetScrollVelocity") => reset_scroll_velocity,
        _ => return None,
    })
}

fn get_scroll_velocity(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, LVector2(Vector2::new(0.0, 0.0)))
}

fn reset_scroll_velocity(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    with_world(lua, |w| w.gui.stop_scroll(this));
    Outcome::ret(lua, ())
}
