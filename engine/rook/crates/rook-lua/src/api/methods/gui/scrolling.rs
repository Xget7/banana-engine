//! ScrollingFrame's inertial scroll velocity: the current speed of a
//! wheel's eased scroll (`rook-gui`'s `input/scrolling.rs`), and clearing
//! it, as creator-docs ScrollingFrame:GetScrollVelocity and
//! ResetScrollVelocity describe.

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

fn get_scroll_velocity(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let velocity = with_world(lua, |w| w.gui.scroll_velocity(&w.dom, this));
    Outcome::ret(lua, LVector2(Vector2::new(velocity.x, velocity.y)))
}

fn reset_scroll_velocity(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    with_world(lua, |w| w.gui.reset_scroll_velocity(this));
    Outcome::ret(lua, ())
}
