//! GamepadService's virtual cursor switch. Rook has no cursor drawing yet;
//! Enable/Disable validate the optional GuiObject and set
//! `GamepadCursorEnabled` (creator-docs GamepadService).

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Value;

use super::super::mutate;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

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
    if let Some(gui) = a.opt_instance(0)? {
        let valid = with_world(lua, |w| {
            !w.dom.is_destroyed(gui) && w.dom.is_a(gui, "GuiObject")
        });
        if !valid {
            return Err(ScriptError(
                "EnableGamepadCursor expects a GuiObject".into(),
            ));
        }
        if !has_gui_root(lua, gui) {
            return Err(ScriptError(
                "EnableGamepadCursor expects a GuiObject parented to a BasePlayerGui".into(),
            ));
        }
    }
    set_cursor_enabled(lua, this, true)
}
