//! VRService's tracked points, touchpad modes and navigation requests.
//! Rook has no VR headset, so tracked points sit at the origin and modes
//! are kept only for scripts that query them.

use mlua::{IntoLua, Lua};
use rook_dom::InstanceId;
use rook_types::CFrame;

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::types::enums::enum_item;
use crate::types::space::cframe::LCFrame;

/// Rook has no VR headset, so every tracked point sits at the origin and
/// none is tracked (Observed: Studio 0.747 without a headset gives the
/// identity CFrame and false for every `Enum.UserCFrame`).
pub(super) fn user_cframe(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.enum_value(lua, 0, "UserCFrame")?;
    Outcome::ret(lua, LCFrame(CFrame::IDENTITY))
}

pub(super) fn user_cframe_enabled(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.enum_value(lua, 0, "UserCFrame")?;
    Outcome::ret(lua, false)
}

fn touchpad_arg(lua: &Lua, a: &Args, i: usize) -> ApiResult<u32> {
    a.enum_value(lua, i, "VRTouchpad")
}

fn thumbstick() -> u32 {
    rook_reflection::database()
        .enum_by_name("VRTouchpadMode")
        .and_then(|e| rook_reflection::enum_item_value(e.id, "VirtualThumbstick"))
        .unwrap_or_default()
}

pub(super) fn get_touchpad_mode(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pad = touchpad_arg(lua, a, 0)?;
    let unset = thumbstick();
    let mode = with_world(lua, |w| {
        w.input.vr_touchpad_modes[pad as usize % w.input.vr_touchpad_modes.len()].unwrap_or(unset)
    });
    Outcome::ret(lua, enum_item(lua, "VRTouchpadMode", mode)?)
}

pub(super) fn set_touchpad_mode(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pad = touchpad_arg(lua, a, 0)?;
    let mode = a.enum_value(lua, 1, "VRTouchpadMode")?;
    let unset = thumbstick();
    let changed = with_world(lua, |w| {
        let slot = &mut w.input.vr_touchpad_modes[pad as usize % w.input.vr_touchpad_modes.len()];
        let changed = slot.unwrap_or(unset) != mode;
        *slot = Some(mode);
        changed
    });
    if changed {
        let pad_item = enum_item(lua, "VRTouchpad", pad)?;
        let mode_item = enum_item(lua, "VRTouchpadMode", mode)?;
        fire(
            lua,
            &SignalKey::event(this, "TouchpadModeChanged"),
            &[pad_item, mode_item],
        );
    }
    Outcome::ret(lua, ())
}

/// Validate and pass along a VR navigation request, firing the local
/// `NavigationRequested(cframe, inputUserCFrame)` event.
pub(super) fn request_navigation(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let cframe = a.userdata::<LCFrame>(0, "CFrame")?.0;
    let user_cframe = a.enum_value(lua, 1, "UserCFrame")?;
    let frame = enum_item(lua, "UserCFrame", user_cframe)?;
    fire(
        lua,
        &SignalKey::event(this, "NavigationRequested"),
        &[LCFrame(cframe).into_lua(lua)?, frame],
    );
    Outcome::ret(lua, ())
}
