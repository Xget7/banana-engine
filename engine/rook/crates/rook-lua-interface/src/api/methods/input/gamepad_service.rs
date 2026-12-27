//! GamepadService's virtual cursor switch. Rook has no cursor drawing yet;
//! Enable/Disable set `GamepadCursorEnabled`
//! (docs/behavior/input/input-actions.md).

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Value;

use super::super::mutate;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};

fn set_cursor_enabled(lua: &Lua, this: InstanceId, on: bool) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, "GamepadCursorEnabled", Value::Bool(on))
    })?;
    Outcome::ret(lua, ())
}

fn has_gui_root(lua: &Lua, id: InstanceId) -> bool {
    with_world(lua, |w| {
        let mut node = w.dom.parent(id);
        while let Some(parent) = node {
            if w.dom.class_name(parent) == "PlayerGui"
                || w.dom.is_a(parent, "BasePlayerGui")
                || w.dom.is_a(parent, "LayerCollector")
            {
                return true;
            }
            node = w.dom.parent(parent);
        }
        false
    })
}

pub(super) fn disable_gamepad_cursor(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    set_cursor_enabled(lua, this, false)
}

pub(super) fn enable_gamepad_cursor(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let target = a.opt_instance(0)?;
    // Studio leaves the cursor off while no gamepad is connected (measured).
    let connected = with_world(lua, |w| w.input.gamepads.iter().any(|pad| pad.connected));
    let on = connected
        && target.is_none_or(|gui| {
            with_world(lua, |w| {
                !w.dom.is_destroyed(gui) && w.dom.is_a(gui, "GuiObject")
            }) && has_gui_root(lua, gui)
        });
    set_cursor_enabled(lua, this, on)
}
