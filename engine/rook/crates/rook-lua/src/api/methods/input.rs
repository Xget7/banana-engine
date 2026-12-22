//! UserInputService and VRService queries, and Player:GetMouse. Input events themselves
//! are fired by the engine, which owns the window.

mod devices;
mod gamepad_service;
mod gamepads;
mod haptic;
mod input_object;
mod key_names;
mod keyboard_mouse;
mod virtual_input;
mod vr;

use mlua::Lua;
use rook_dom::InstanceId;

use super::RawMethod;
use crate::api::instance::push_instance;
use crate::runtime::ctx::{ApiResult, Outcome};

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    use devices::*;
    use gamepad_service::*;
    use gamepads::*;
    use haptic::*;
    use input_object::*;
    use key_names::*;
    use keyboard_mouse::*;
    use virtual_input::*;
    use vr::*;
    Some(match (owner, name) {
        ("InputObject", "IsModifierKeyDown") => modifier_key_down,
        ("GamepadService", "DisableGamepadCursor") => disable_gamepad_cursor,
        ("GamepadService", "EnableGamepadCursor") => enable_gamepad_cursor,
        ("HapticEffect", "GetWaveformKeys") => get_waveform_keys,
        ("HapticEffect", "Play") => play,
        ("HapticEffect", "SetWaveformKeys") => set_waveform_keys,
        ("HapticEffect", "Stop") => stop,
        ("HapticService", "GetMotor") => get_motor,
        ("HapticService", "IsMotorSupported") => is_motor_supported,
        ("HapticService", "IsVibrationSupported") => is_vibration_supported,
        ("HapticService", "SetMotor") => set_motor,
        ("UserInputService", "CreateVirtualInput") => create_virtual_input,
        ("VirtualInput", "SendKey") => send_key,
        ("VirtualInput", "SendMouseButton") => send_mouse_button,
        ("VirtualInput", "SendMouseDelta") => send_mouse_delta,
        ("VirtualInput", "SendMousePosition") => send_mouse_position,
        ("VirtualInput", "SendPointerAction") => send_pointer_action,
        ("VirtualInput", "SendTextInput") => send_text_input,
        ("VirtualInput", "SendTouch") => send_touch,
        ("UserInputService", "GetDeviceAcceleration") => get_device_acceleration,
        ("UserInputService", "GetDeviceGravity") => get_device_gravity,
        ("UserInputService", "GetDeviceRotation") => get_device_rotation,
        ("UserInputService" | "VRService", "RecenterUserHeadCFrame") => recenter_user_head_cframe,
        ("UserInputService" | "VRService", "GetUserCFrame") => user_cframe,
        ("UserInputService", "IsKeyDown") => is_key_down,
        ("UserInputService", "IsMouseButtonPressed") => is_mouse_button_pressed,
        ("UserInputService", "GetMouseLocation") => get_mouse_location,
        ("UserInputService", "GetMouseDelta") => get_mouse_delta,
        ("UserInputService", "GetKeysPressed") => get_keys_pressed,
        ("UserInputService", "GetMouseButtonsPressed") => get_mouse_buttons_pressed,
        ("UserInputService", "GetLastInputType") => last_input_type,
        ("UserInputService", "GetPlatform") => platform,
        ("UserInputService", "GetConnectedGamepads") => connected_gamepads,
        ("UserInputService", "GetGamepadConnected") => gamepad_connected,
        ("UserInputService", "GetGamepadState") => gamepad_state,
        ("UserInputService", "GetSupportedGamepadKeyCodes") => supported_keys,
        ("UserInputService", "GamepadSupports") => gamepad_supports,
        ("UserInputService", "IsGamepadButtonDown") => is_gamepad_button_down,
        ("UserInputService", "GetNavigationGamepads") => navigation_gamepads,
        ("UserInputService", "IsNavigationGamepad") => is_navigation_gamepad,
        ("UserInputService", "SetNavigationGamepad") => set_navigation_gamepad,
        ("UserInputService", "GetStringForKeyCode") => string_for_key,
        ("UserInputService", "GetImageForKeyCode") => image_for_key,
        ("Player", "GetMouse") => get_mouse,
        ("VRService", "GetUserCFrameEnabled") => user_cframe_enabled,
        ("VRService", "GetTouchpadMode") => get_touchpad_mode,
        ("VRService", "SetTouchpadMode") => set_touchpad_mode,
        ("VRService", "RequestNavigation") => request_navigation,
        _ => return None,
    })
}

/// A Luau array of these instances.
fn sequence(lua: &Lua, ids: Vec<InstanceId>) -> ApiResult<Outcome> {
    let t = lua.create_table()?;
    for (i, id) in ids.into_iter().enumerate() {
        t.raw_set(i + 1, push_instance(lua, id)?)?;
    }
    Outcome::ret(lua, t)
}

/// Rook runs on desktops; scripts tell them apart only for platform
/// features Rook doesn't have.
fn platform(lua: &Lua, _: InstanceId, _: &crate::runtime::ctx::args::Args) -> ApiResult<Outcome> {
    let name = if cfg!(target_os = "macos") {
        "OSX"
    } else {
        "Windows"
    };
    Outcome::ret(lua, crate::types::enums::named_item(lua, "Platform", name)?)
}
