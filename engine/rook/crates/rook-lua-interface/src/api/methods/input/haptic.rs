//! HapticService's motor queries and stored values, and HapticEffect's
//! waveform. Rook has no haptic output hardware, so it reports no vibration
//! or motor support and a playback does nothing; SetMotor/GetMotor still keep
//! the values a script set.

use mlua::{Lua, MultiValue, Value as LuaValue};
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use crate::interface_area::INTERFACE;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::float_curve::{FloatKey, LFloatCurveKey};

#[derive(Debug, Default, Clone)]
pub(crate) struct Haptics {
    keys: FxHashMap<InstanceId, Vec<FloatKey>>,
}

impl Haptics {
    pub(crate) fn keys(&self, effect: InstanceId) -> &[FloatKey] {
        self.keys.get(&effect).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn set_keys(&mut self, effect: InstanceId, keys: Vec<FloatKey>) {
        if keys.is_empty() {
            self.keys.remove(&effect);
        } else {
            self.keys.insert(effect, keys);
        }
    }

    pub(crate) fn forget(&mut self, effect: InstanceId) {
        self.keys.remove(&effect);
    }
}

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

pub(super) fn play_or_stop(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, ())
}

/// `HapticEffect:SetWaveformKeys(keys)`: keeps a sorted copy of the array of
/// FloatCurveKeys for GetWaveformKeys, only on a Custom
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
    with_world(lua, |w| w.area[INTERFACE].haptics.set_keys(this, keys));
    Outcome::ret(lua, ())
}

/// `HapticEffect:GetWaveformKeys()`: a new array of copies, only for a
/// Custom effect (creator-docs: "HapticEffect.Type is not Custom").
pub(super) fn get_waveform_keys(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let keys = with_world(lua, |w| {
        if !is_custom(w, this) {
            return Err(ScriptError("HapticEffect.Type is not Custom".into()));
        }
        Ok(w.area[INTERFACE].haptics.keys(this).to_vec())
    })?;
    let table = lua.create_table()?;
    for (index, key) in keys.into_iter().enumerate() {
        table.raw_set(index + 1, LFloatCurveKey(key))?;
    }
    Outcome::ret(lua, table)
}
