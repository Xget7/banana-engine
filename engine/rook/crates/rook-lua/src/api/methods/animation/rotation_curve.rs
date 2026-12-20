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
use crate::runtime::ctx::args::Args;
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

fn index_arg(a: &Args, i: usize) -> ApiResult<i32> {
    Ok(rook_types::int32(a.number(i)?))
}

fn key_arg(a: &Args, i: usize) -> ApiResult<RotationKey> {
    Ok(a.userdata::<LRotationCurveKey>(i, "RotationCurveKey")?.0)
}

fn get_key_at_index(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = index_arg(a, 0)?;
    let key = with_world(lua, |w| {
        let keys = w.rotation_curves.get(this);
        if index < 1 || index as usize > keys.len() {
            return None;
        }
        Some(keys[index as usize - 1])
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
    let time = a.number(0)?;
    let (before, after) = with_world(lua, |w| {
        let keys = w.rotation_curves.get(this);
        let len = keys.len();
        // Creator Hub: the last key at or before time, else the lesser of
        // 1 and the length; the first key at or after time, else the length.
        let before = keys
            .iter()
            .rposition(|k| k.time <= time)
            .map_or(len.min(1), |i| i + 1);
        let after = keys
            .iter()
            .position(|k| k.time >= time)
            .map_or(len, |i| i + 1);
        (before, after)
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
    let time = a.number(0)?;
    let value = with_world(lua, |w| sample(w.rotation_curves.get(this), time));
    Outcome::ret(lua, LCFrame(value))
}

fn insert_key(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = key_arg(a, 0)?;
    let (added, index) = with_world(lua, |w| {
        let keys = w.rotation_curves.keys_mut(this);
        let at = keys.partition_point(|k| k.time < key.time);
        if keys.get(at).is_some_and(|k| k.time == key.time) {
            keys[at] = key;
            (false, at + 1)
        } else {
            keys.insert(at, key);
            (true, at + 1)
        }
    });
    let table = lua.create_table_with_capacity(2, 0)?;
    table.raw_set(1, added)?;
    table.raw_set(2, index)?;
    Outcome::ret(lua, table)
}

fn remove_key_at_index(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let start = index_arg(a, 0)?;
    let count = match a.opt_number(1)? {
        Some(n) => rook_types::int32(n),
        None => 1,
    };
    let removed = with_world(lua, |w| {
        let len = w.rotation_curves.len(this);
        if start < 1 || start as usize > len || count < 1 {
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

fn set_keys(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let LuaValue::Table(list) = a.get(0) else {
        return Err(a.wrong(0, "table"));
    };
    let mut incoming = Vec::new();
    for value in list.sequence_values::<LuaValue>() {
        let LuaValue::UserData(ud) = value? else {
            return Err(ScriptError(
                "Unable to cast value to RotationCurveKey".into(),
            ));
        };
        let Some(key) = crate::runtime::ctx::args::borrow_clone::<LRotationCurveKey>(&ud) else {
            return Err(ScriptError(
                "Unable to cast value to RotationCurveKey".into(),
            ));
        };
        incoming.push(key.0);
    }
    // Creator Hub: sorted by time first, then keys at duplicated times are
    // removed stably. A stable sort keeps the caller's order among equal
    // times; the later key replaces the earlier one, as InsertKey does
    // (Inference: the page does not say which duplicate survives).
    incoming.sort_by(|a, b| a.time.total_cmp(&b.time));
    let mut keys: Vec<RotationKey> = Vec::with_capacity(incoming.len());
    for key in incoming {
        match keys.last_mut() {
            Some(last) if last.time == key.time => *last = key,
            _ => keys.push(key),
        }
    }
    let count = keys.len();
    with_world(lua, |w| w.rotation_curves.keep(this, keys));
    Outcome::ret(lua, count as i32)
}

/// The curve's rotation at `time`. An empty curve is the identity CFrame
/// (creator-docs). Before the first key and after the last the end values
/// hold (Inference, inherited from the FloatCurve sampler).
///
/// Only the rotational part is evaluated: the position of a key's CFrame is
/// ignored (creator-docs), and the result has zero position.
pub(super) fn sample(keys: &[RotationKey], time: f64) -> CFrame {
    let Some(first) = keys.first() else {
        return CFrame::IDENTITY;
    };
    let last = keys.last().expect("checked first");
    // A NaN time is unordered against every key, so no segment brackets it
    // (Inference: creator-docs does not define a NaN time).
    if time.is_nan() {
        return CFrame::IDENTITY;
    }
    if time <= first.time {
        return rotation_only(first.value);
    }
    if time >= last.time {
        return rotation_only(last.value);
    }
    let i = keys.partition_point(|k| k.time <= time) - 1;
    let a = &keys[i];
    let b = &keys[i + 1];
    let span = b.time - a.time;
    if span <= 0.0 {
        return rotation_only(b.value);
    }
    let s = (time - a.time) / span;
    let mode = a.interpolation;
    if mode == interpolation_value("Constant") {
        return rotation_only(a.value);
    }
    let q0 = quat(a.value);
    let q1 = quat(b.value);
    if mode == interpolation_value("Linear") {
        return with_rotation(q0.slerp(q1, s as f32));
    }
    // Cubic: a Hermite spline over the shortest-arc angle between the two
    // rotations. The tangents are slopes in radians per second (Inference:
    // Creator Hub says "desired tangent (slope)" without a unit).
    let mut delta = q1 * q0.inverse();
    if delta.w < 0.0 {
        delta = -delta;
    }
    let (axis, angle) = delta.to_axis_angle();
    let m0 = a.right_tangent.unwrap_or(0.0) as f32;
    let m1 = b.left_tangent.unwrap_or(0.0) as f32;
    let span = span as f32;
    let s = s as f32;
    let s2 = s * s;
    let s3 = s2 * s;
    let h10 = s3 - 2.0 * s2 + s;
    let h01 = -2.0 * s3 + 3.0 * s2;
    let h11 = s3 - s2;
    let angle = h10 * span * m0 + h01 * angle + h11 * span * m1;
    with_rotation(Quat::from_axis_angle(axis, angle) * q0)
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
