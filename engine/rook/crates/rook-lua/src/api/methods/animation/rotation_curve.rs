//! RotationCurve: a sorted list of RotationCurveKeys and the sampling
//! methods over them (creator-docs RotationCurve). The keys are runtime
//! state kept by instance id, like FloatCurve's; `Length` reads the count
//! through `properties::rotation_curve`.
//!
//! Where creator-docs leaves a detail open (error wording, the tangent
//! units, a non-finite time), the choice is marked Inference in
//! docs/behavior/animation/rotation-curve.md instead of being claimed as
//! measured.

use glam::{Mat3, Quat, Vec3};
use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::CFrame;
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::runtime::ctx::args::{Args, cast_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::LCFrame;
use crate::types::float_curve::interpolation_value;
use crate::types::rotation_curve::{LRotationCurveKey, RotationKey};

/// Every RotationCurve's keys, by instance, always sorted by ascending
/// time with no two keys at the same time.
#[derive(Debug, Default)]
pub(crate) struct RotationCurves {
    keys: FxHashMap<InstanceId, Vec<RotationKey>>,
}

impl RotationCurves {
    pub(crate) fn get(&self, curve: InstanceId) -> &[RotationKey] {
        self.keys.get(&curve).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn len(&self, curve: InstanceId) -> usize {
        self.keys.get(&curve).map_or(0, Vec::len)
    }

    fn keys_mut(&mut self, curve: InstanceId) -> &mut Vec<RotationKey> {
        self.keys.entry(curve).or_default()
    }

    fn keep(&mut self, curve: InstanceId, keys: Vec<RotationKey>) {
        if keys.is_empty() {
            self.keys.remove(&curve);
        } else {
            self.keys.insert(curve, keys);
        }
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.keys.remove(&id);
    }
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("RotationCurve", "GetKeyAtIndex") => get_key_at_index,
        ("RotationCurve", "GetKeyIndicesAtTime") => get_key_indices_at_time,
        ("RotationCurve", "GetKeys") => get_keys,
        ("RotationCurve", "GetValueAtTime") => get_value_at_time,
        ("RotationCurve", "InsertKey") => insert_key,
        ("RotationCurve", "RemoveKeyAtIndex") => remove_key_at_index,
        ("RotationCurve", "SetKeys") => set_keys,
        _ => return None,
    })
}

fn number_arg(a: &Args, i: usize) -> ApiResult<f64> {
    match a.get(i) {
        LuaValue::Boolean(b) => Ok(if *b { 1.0 } else { 0.0 }),
        _ => a.number(i),
    }
}

fn opt_number_arg(a: &Args, i: usize) -> ApiResult<Option<f64>> {
    match a.get(i) {
        LuaValue::Nil => Ok(None),
        LuaValue::Boolean(b) => Ok(Some(if *b { 1.0 } else { 0.0 })),
        _ => a.opt_number(i),
    }
}

fn index_arg(a: &Args, i: usize) -> ApiResult<i32> {
    Ok(number_arg(a, i)?.round() as i32)
}

fn key_arg(a: &Args, i: usize) -> ApiResult<RotationKey> {
    Ok(a.userdata::<LRotationCurveKey>(i, "RotationCurveKey")?.0)
}

fn get_key_at_index(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = index_arg(a, 0)?;
    let key = with_world(lua, |w| {
        let keys = w.rotation_curves.get(this);
        if index < 2 {
            return None;
        }
        keys.get((index - 2) as usize).copied()
    });
    let Some(key) = key else {
        // Inference: no Creator Hub page gives the wording.
        return Err(ScriptError(
            "RotationCurve:GetKeyAtIndex index out of range".into(),
        ));
    };
    Outcome::ret(lua, LRotationCurveKey(key))
}

fn get_key_indices_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = number_arg(a, 0)?;
    let (before, after) = with_world(lua, |w| {
        let keys = w.rotation_curves.get(this);
        let len = keys.len();
        if len == 0 {
            return (0, 0);
        }
        if len == 1 {
            return (1, 1);
        }
        let before = keys
            .iter()
            .rposition(|k| k.time <= time)
            .map_or(1, |i| (i + 1).min(len - 1));
        (before, before + 1)
    });
    let table = lua.create_table_with_capacity(2, 0)?;
    table.raw_set(1, before)?;
    table.raw_set(2, after)?;
    Outcome::ret(lua, table)
}

fn get_keys(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let keys = with_world(lua, |w| w.rotation_curves.get(this).to_vec());
    let table = lua.create_table_with_capacity(keys.len(), 0)?;
    for (index, key) in keys.into_iter().enumerate() {
        table.raw_set(index + 1, LRotationCurveKey(key))?;
    }
    Outcome::ret(lua, table)
}

fn get_value_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = number_arg(a, 0)?;
    let value = with_world(lua, |w| sample(w.rotation_curves.get(this), time));
    match value {
        Some(value) => Outcome::ret(lua, LCFrame(value)),
        None => Outcome::ret(lua, LuaValue::Nil),
    }
}

fn insert_key(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = key_arg(a, 0)?;
    let (added, index) = with_world(lua, |w| {
        let keys = w.rotation_curves.keys_mut(this);
        let at = keys.partition_point(|k| k.time < key.time);
        if keys.get(at).is_some_and(|k| k.time == key.time) {
            keys[at] = key;
            (false, at)
        } else {
            keys.insert(at, key);
            (true, at)
        }
    });
    let table = lua.create_table_with_capacity(2, 0)?;
    table.raw_set(1, added)?;
    table.raw_set(2, index)?;
    Outcome::ret(lua, table)
}

fn remove_key_at_index(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let start = index_arg(a, 0)?;
    let count = match opt_number_arg(a, 1)? {
        Some(n) => rook_types::int32(n),
        None => 1,
    };
    if start < 1 {
        return Err(ScriptError(
            "Invalid argument provided: startingIndex.".into(),
        ));
    }
    if count < 0 {
        return Err(ScriptError("Invalid argument provided: count.".into()));
    }
    let removed = with_world(lua, |w| {
        let len = w.rotation_curves.len(this);
        if start as usize > len || count < 1 {
            return 0;
        }
        let from = start as usize - 1;
        let to = (from + count as usize).min(len);
        let mut keys = w.rotation_curves.get(this).to_vec();
        keys.drain(from..to);
        w.rotation_curves.keep(this, keys);
        to - from
    });
    Outcome::ret(lua, removed as i32)
}

fn is_dictionary(t: &mlua::Table) -> bool {
    t.raw_get::<LuaValue>(1).is_ok_and(|v| v.is_nil()) && !t.is_empty()
}

fn set_keys(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let value = a.get(0);
    if value.is_nil() {
        return Err(a.missing(0));
    }
    let LuaValue::Table(list) = value else {
        return Err(ScriptError(format!(
            "Unable to cast {} to Array",
            cast_name(value)
        )));
    };
    if is_dictionary(list) {
        return Err(ScriptError("Unable to cast Dictionary to Array".into()));
    }
    if list.sequence_values::<LuaValue>().next().is_some() {
        return Err(ScriptError("Variant cast failed".into()));
    }
    with_world(lua, |w| w.rotation_curves.keep(this, Vec::new()));
    Outcome::ret(lua, 0)
}

/// The curve's rotation at `time`, or None when it holds no key.
/// Before the first key and after the last the end values hold. A NaN time
/// returns the first key's rotation.
///
/// Only the rotational part is evaluated: the position of a key's CFrame is
/// ignored (creator-docs), and the result has zero position.
pub(super) fn sample(keys: &[RotationKey], time: f64) -> Option<CFrame> {
    let first = keys.first()?;
    let last = keys.last().expect("checked first");
    if time.is_nan() || time <= first.time {
        return Some(rotation_only(first.value));
    }
    if time >= last.time {
        return Some(rotation_only(last.value));
    }
    let i = keys.partition_point(|k| k.time <= time) - 1;
    let a = &keys[i];
    let b = &keys[i + 1];
    let span = b.time - a.time;
    if span <= 0.0 {
        return Some(rotation_only(b.value));
    }
    let s = (time - a.time) / span;
    let mode = a.interpolation;
    if mode == interpolation_value("Constant") {
        return Some(rotation_only(a.value));
    }
    let q0 = quat(a.value);
    let q1 = quat(b.value);
    if mode == interpolation_value("Linear") {
        return Some(with_rotation(q0.slerp(q1, s as f32)));
    }
    // Cubic: a Hermite spline over the shortest-arc angle between the two
    // rotations, with tangent slopes as multiples of that angle over the
    // normalized span.
    let mut delta = q1 * q0.inverse();
    if delta.w < 0.0 {
        delta = -delta;
    }
    let (axis, angle) = delta.to_axis_angle();
    let m0 = a.right_tangent.unwrap_or(0.0) * f64::from(angle);
    let m1 = b.left_tangent.unwrap_or(0.0) * f64::from(angle);
    let s = s as f32;
    let s2 = s * s;
    let s3 = s2 * s;
    let h10 = s3 - 2.0 * s2 + s;
    let h01 = -2.0 * s3 + 3.0 * s2;
    let h11 = s3 - s2;
    let angle = h10 * m0 as f32 + h01 * angle + h11 * m1 as f32;
    Some(with_rotation(Quat::from_axis_angle(axis, angle) * q0))
}

fn quat(cf: CFrame) -> Quat {
    Quat::from_mat3(&cf.rotation).normalize()
}

fn rotation_only(cf: CFrame) -> CFrame {
    CFrame {
        position: Vec3::ZERO,
        rotation: cf.rotation,
    }
}

fn with_rotation(q: Quat) -> CFrame {
    CFrame {
        position: Vec3::ZERO,
        rotation: Mat3::from_quat(q.normalize()),
    }
}
