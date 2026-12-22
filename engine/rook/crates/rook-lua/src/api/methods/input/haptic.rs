//! HapticService's motor queries and stored values, and HapticEffect's
//! waveform and playback lifecycle. Rook has no haptic output hardware, so
//! it reports no vibration or motor support and a playback only delivers
//! Ended; SetMotor/GetMotor still keep the values a script set.

use mlua::{Lua, MultiValue, Value as LuaValue};
use rook_dom::InstanceId;

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::scheduler::Queue;
use crate::runtime::signal::SignalKey;
use crate::runtime::world::Job;
use crate::types::float_curve::{FloatKey, LFloatCurveKey};

pub(super) fn get_motor(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let input = a.enum_value(lua, 0, "UserInputType")?;
    let motor = a.enum_value(lua, 1, "VibrationMotor")?;
    let values = with_world(lua, |w| w.input.haptic_motors.get(&(input, motor)).cloned());
    Outcome::ret(lua, MultiValue::from_vec(values.unwrap_or_default()))
}

pub(super) fn is_motor_supported(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.enum_value(lua, 0, "UserInputType")?;
    a.enum_value(lua, 1, "VibrationMotor")?;
    Outcome::ret(lua, false)
}

pub(super) fn is_vibration_supported(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.enum_value(lua, 0, "UserInputType")?;
    Outcome::ret(lua, false)
}

pub(super) fn set_motor(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let input = a.enum_value(lua, 0, "UserInputType")?;
    let motor = a.enum_value(lua, 1, "VibrationMotor")?;
    let values = a.rest(2);
    with_world(lua, |w| {
        w.input.haptic_motors.insert((input, motor), values)
    });
    Outcome::ret(lua, ())
}

fn custom_type() -> u32 {
    rook_reflection::database()
        .enum_by_name("HapticEffectType")
        .and_then(|e| e.item_value("Custom"))
        .expect("HapticEffectType is in the API dump")
}

fn is_custom(w: &crate::runtime::world::World, effect: InstanceId) -> bool {
    w.dom.enum_property(effect, "Type") == Some(custom_type())
}

/// How long a Play would last: a non-looped Custom waveform ends at its last
/// key's time, in milliseconds (Inference: creator-docs gives no duration for
/// the built-in types).
fn duration(w: &crate::runtime::world::World, effect: InstanceId) -> Option<f64> {
    if w.dom.bool_property(effect, "Looped") == Some(true) || !is_custom(w, effect) {
        return None;
    }
    let last = w.input.haptics.keys(effect).last()?;
    Some((last.time / 1000.0).max(0.0))
}

/// `HapticEffect:Play`: starts the playback. Nothing vibrates without haptic
/// hardware; a Custom waveform schedules the Ended event for its length.
pub(super) fn play(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let scheduled = with_world(lua, |w| {
        let generation = w.input.haptics.play(this);
        duration(w, this).map(|seconds| (generation, seconds))
    });
    if let Some((generation, seconds)) = scheduled {
        let func = lua.create_function(move |lua, ()| {
            if with_world(lua, |w| w.input.haptics.complete(this, generation)) {
                crate::runtime::threads::fire(lua, &SignalKey::event(this, "Ended"), &[]);
            }
            Ok(())
        })?;
        with_world(lua, |w| {
            w.scheduler.schedule(
                Queue::Task,
                seconds,
                Job::Call {
                    func,
                    args: Vec::new(),
                    legacy_since: None,
                },
            );
        });
    }
    Outcome::ret(lua, ())
}

/// `HapticEffect:Stop`: ends the playback without firing Ended
/// (creator-docs HapticEffect.Ended).
pub(super) fn stop(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    with_world(lua, |w| {
        w.input.haptics.stop(this);
    });
    Outcome::ret(lua, ())
}

/// `HapticEffect:SetWaveformKeys(keys)`: keeps a sorted copy of the array of
/// FloatCurveKeys for GetWaveformKeys and later playbacks, only on a Custom
/// effect.
pub(super) fn set_waveform_keys(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let LuaValue::Table(list) = a.get(0) else {
        return Err(a.wrong(0, "table"));
    };
    if !with_world(lua, |w| is_custom(w, this)) {
        return Err(ScriptError(
            "Cannot modify non-custom haptic effect!".into(),
        ));
    }
    let mut keys: Vec<FloatKey> = Vec::new();
    for value in list.sequence_values::<LuaValue>() {
        let LuaValue::UserData(ud) = value? else {
            return Err(ScriptError("Unable to cast value to FloatCurveKey".into()));
        };
        let Some(key) = crate::runtime::ctx::args::borrow_clone::<LFloatCurveKey>(&ud) else {
            return Err(ScriptError("Unable to cast value to FloatCurveKey".into()));
        };
        keys.push(key.0);
    }
    keys.sort_by(|a, b| a.time.total_cmp(&b.time));
    with_world(lua, |w| w.input.haptics.set_keys(this, keys));
    Outcome::ret(lua, ())
}

/// `HapticEffect:GetWaveformKeys()`: a new array of copies, only for a
/// Custom effect (creator-docs: "HapticEffect.Type is not Custom").
pub(super) fn get_waveform_keys(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let keys = with_world(lua, |w| {
        if !is_custom(w, this) {
            return Err(ScriptError("HapticEffect.Type is not Custom".into()));
        }
        Ok(w.input.haptics.keys(this).to_vec())
    })?;
    let table = lua.create_table()?;
    for (index, key) in keys.into_iter().enumerate() {
        table.raw_set(index + 1, LFloatCurveKey(key))?;
    }
    Outcome::ret(lua, table)
}
