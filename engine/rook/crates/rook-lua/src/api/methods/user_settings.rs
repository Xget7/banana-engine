//! UserGameSettings' members, and the GuiService and SoundService ones
//! that change the player's settings (docs/behavior/user-settings.md).

use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_reflection::members::Security;
use rook_types::Value;

use super::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;

const ONBOARDINGS: &[&str] = &["DynamicThumbstick"];

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("UserGameSettings", "InFullScreen") => in_full_screen,
        ("UserGameSettings", "InStudioMode") => in_studio_mode,
        ("UserGameSettings", "GetCameraYInvertValue") => camera_y_invert_value,
        ("UserGameSettings", "GetOnboardingCompleted") => get_onboarding_completed,
        ("UserGameSettings", "SetCameraYInvertVisible") => camera_y_invert_visible,
        ("UserGameSettings", "SetGamepadCameraSensitivityVisible") => gamepad_sensitivity_visible,
        ("UserGameSettings", "SetOnboardingCompleted") => set_onboarding_completed,
        ("UserSettings", "Reset") => reset,
        ("GuiService", "ToggleFullscreen") => toggle_fullscreen,
        ("SoundService", "GetOutputDevices") => get_output_devices,
        ("SoundService", "SetOutputDevice") => set_output_device,
        _ => return None,
    })
}

fn flag(lua: &Lua, this: InstanceId, name: &str) -> bool {
    with_world(lua, |w| w.dom.bool_property(this, name)) == Some(true)
}

/// Approximation: Roblox reports the window; Rook's player keeps its
/// window as `Fullscreen` says, so the setting is the answer.
fn in_full_screen(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, flag(lua, this, "Fullscreen"))
}

fn in_studio_mode(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, false)
}

fn onboarding(id: &str) -> ApiResult<()> {
    if ONBOARDINGS.contains(&id) {
        Ok(())
    } else {
        Err(ScriptError(format!("{id} is not a valid onboarding ID")))
    }
}

fn completed(dom: &rook_dom::Dom, game: InstanceId) -> Vec<String> {
    dom.string_property(game, "OnboardingsCompleted")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect()
}

fn get_onboarding_completed(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = a.string(0)?;
    onboarding(&id)?;
    let done = with_world(lua, |w| completed(&w.dom, this).iter().any(|e| e == &id));
    Outcome::ret(lua, done)
}

fn set_onboarding_completed(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = a.string(0)?;
    onboarding(&id)?;
    mutate(lua, |w| {
        let mut done = completed(&w.dom, this);
        if done.iter().any(|e| e == &id) {
            return Ok(());
        }
        done.push(id);
        w.dom
            .set_property_by_name(this, "OnboardingsCompleted", Value::String(done.join(",")))
    })?;
    Outcome::ret(lua, ())
}

/// `UserSettings:Reset()`: every saved setting back to Roblox's default.
/// The settings properties are RobloxScriptSecurity, so a game script is
/// denied before anything changes, as creator-docs say a LocalScript fails.
fn reset(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let core = crate::api::scripts::caller_is_core(lua);
    let settings = rook_reflection::members()
        .classes
        .get("UserGameSettings")
        .expect("UserGameSettings in the member list");
    for (name, _) in crate::user_settings::defaults() {
        let security = settings
            .property_security
            .get(name)
            .map_or(Security::None, |s| s[1]);
        let allowed = if core {
            !matches!(
                security,
                Security::RobloxSecurity | Security::NotAccessibleSecurity
            )
        } else {
            security == Security::None
        };
        if !allowed {
            return Err(ScriptError(format!(
                "The current thread cannot call 'Reset' (lacking capability {})",
                security.capability()
            )));
        }
    }
    mutate(lua, |w| {
        let game = match crate::user_settings::game_settings(&w.dom, this) {
            Some(game) => game,
            None => crate::user_settings::complete(&mut w.dom, this),
        };
        for (name, value) in crate::user_settings::defaults() {
            w.dom.set_property_by_name(game, name, value)?;
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

/// What the camera scripts multiply vertical turning by: -1 when the
/// player inverted it (creator-docs UserGameSettings:GetCameraYInvertValue).
fn camera_y_invert_value(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let value = if flag(lua, this, "CameraYInverted") {
        -1
    } else {
        1
    };
    Outcome::ret(lua, value)
}

/// The camera scripts say they follow `CameraYInverted`, so the menu
/// offers it (creator-docs UserGameSettings:SetCameraYInvertVisible).
fn camera_y_invert_visible(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, "IsUsingCameraYInverted", Value::Bool(true))
    })?;
    Outcome::ret(lua, ())
}

/// The camera scripts say they follow `GamepadCameraSensitivity`, so the
/// menu offers it (creator-docs
/// UserGameSettings:SetGamepadCameraSensitivityVisible).
fn gamepad_sensitivity_visible(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, "IsUsingGamepadCameraSensitivity", Value::Bool(true))
    })?;
    Outcome::ret(lua, ())
}

/// The settings menu's fullscreen switch: the setting flips, which the
/// player's window follows, and `FullscreenChanged` says so.
fn toggle_fullscreen(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let (game, on) = mutate(lua, |w| {
        let (_, game) = crate::user_settings::ensure(w);
        let on = w.dom.bool_property(game, "Fullscreen") != Some(true);
        w.dom
            .set_property_by_name(game, "Fullscreen", Value::Bool(on))?;
        Ok((game, on))
    })?;
    fire(
        lua,
        &SignalKey::event(game, "FullscreenChanged"),
        &[LuaValue::Boolean(on)],
    );
    Outcome::ret(lua, ())
}

/// The settings menu's Output Device list: names, ids and the chosen
/// one's index, 1-based. Measured in Studio: first the system's default,
/// named as that device, then every device by the system's name for it.
/// The default's id is "" (Roblox's own script names it "Default (...)"
/// for that); Rook gives the others their name as id (Inference: Roblox's
/// ids are the system's, which only come back to `SetOutputDevice`).
fn get_output_devices(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let (devices, chosen) = with_world(lua, |w| {
        let chosen = w
            .user_settings
            .and_then(|root| crate::user_settings::game_settings(&w.dom, root))
            .and_then(|game| crate::user_settings::output_device(&w.dom, game));
        (w.output_devices.clone(), chosen)
    });
    let Some(default) = devices.default else {
        // No device: an empty list, which the menu shows as no choices.
        return Outcome::ret(lua, (lua.create_table()?, lua.create_table()?, 0));
    };
    let mut names = vec![default];
    let mut ids = vec![String::new()];
    names.extend(devices.names.iter().cloned());
    ids.extend(devices.names);
    let index = chosen
        .and_then(|c| ids.iter().position(|id| *id == c))
        .unwrap_or(0);
    Outcome::ret(
        lua,
        (
            lua.create_sequence_from(names)?,
            lua.create_sequence_from(ids)?,
            index + 1,
        ),
    )
}

/// Play through the device with this id from now on, and keep the choice
/// (`RookOutputDevice`); "" is the system's default.
fn set_output_device(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = a.string(1)?;
    let device = (!id.is_empty()).then_some(id);
    with_world(lua, |w| crate::user_settings::set_output_device(w, device));
    Outcome::ret(lua, ())
}
