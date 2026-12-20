//! FloatCurve: a sorted list of FloatCurveKeys and the sampling methods
//! over them (creator-docs FloatCurve). The keys are runtime state kept by
//! instance id, like Path2D's control points; `Length` reads the count
//! through `properties::float_curve`.
//!
//! Where creator-docs leaves a detail open (error wording, which duplicate
//! SetKeys keeps, tangents left nil), the choice is marked Inference in
//! docs/behavior/animation/float-curve.md instead of being claimed as
//! measured.

use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::float_curve::{FloatKey, LFloatCurveKey, interpolation_value};

/// Every FloatCurve's keys, by instance, always sorted by ascending time
/// with no two keys at the same time.
#[derive(Debug, Default)]
pub(crate) struct FloatCurves {
    keys: FxHashMap<InstanceId, Vec<FloatKey>>,
}

impl FloatCurves {
    pub(crate) fn get(&self, curve: InstanceId) -> &[FloatKey] {
        self.keys.get(&curve).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn len(&self, curve: InstanceId) -> usize {
        self.keys.get(&curve).map_or(0, Vec::len)
    }

    fn keys_mut(&mut self, curve: InstanceId) -> &mut Vec<FloatKey> {
        self.keys.entry(curve).or_default()
    }

    fn keep(&mut self, curve: InstanceId, keys: Vec<FloatKey>) {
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
        ("FloatCurve", "GetKeyAtIndex") => get_key_at_index,
        ("FloatCurve", "GetKeyIndicesAtTime") => get_key_indices_at_time,
        ("FloatCurve", "GetKeys") => get_keys,
        ("FloatCurve", "GetValueAtTime") => get_value_at_time,
        ("FloatCurve", "InsertKey") => insert_key,
        ("FloatCurve", "RemoveKeyAtIndex") => remove_key_at_index,
        ("FloatCurve", "SetKeys") => set_keys,
        _ => return None,
    })
}

fn index_arg(a: &Args, i: usize) -> ApiResult<i32> {
    Ok(rook_types::int32(a.number(i)?))
}

fn key_arg(a: &Args, i: usize) -> ApiResult<FloatKey> {
    Ok(a.userdata::<LFloatCurveKey>(i, "FloatCurveKey")?.0)
}

fn get_key_at_index(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = index_arg(a, 0)?;
    let key = with_world(lua, |w| {
        let keys = w.float_curves.get(this);
        if index < 1 || index as usize > keys.len() {
            return None;
        }
        Some(keys[index as usize - 1])
    });
    let Some(key) = key else {
        // Inference: no Creator Hub page gives the wording.
        return Err(ScriptError(
            "FloatCurve:GetKeyAtIndex index out of range".into(),
        ));
    };
    Outcome::ret(lua, LFloatCurveKey(key))
}

fn get_key_indices_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = a.number(0)?;
    let (before, after) = with_world(lua, |w| {
        let keys = w.float_curves.get(this);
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
    let keys = with_world(lua, |w| w.float_curves.get(this).to_vec());
    let table = lua.create_table_with_capacity(keys.len(), 0)?;
    for (index, key) in keys.into_iter().enumerate() {
        table.raw_set(index + 1, LFloatCurveKey(key))?;
    }
    Outcome::ret(lua, table)
}

fn get_value_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = a.number(0)?;
    let value = with_world(lua, |w| sample(w.float_curves.get(this), time));
    match value {
        Some(v) => Outcome::ret(lua, v),
        None => Outcome::ret(lua, LuaValue::Nil),
    }
}

/// The curve's value at `time`, or None when it holds no key.
///
/// Before the first key and after the last the end values hold. Inside a
/// segment the key on the left chooses the mode: Constant holds its value,
/// Linear interpolates, and Cubic is a Hermite spline using that key's right
/// tangent and the next key's left tangent (0 when nil, as creator-docs says
/// an uninitialized tangent evaluates as 0).
pub(super) fn sample(keys: &[FloatKey], time: f64) -> Option<f64> {
    let first = keys.first()?;
    let last = keys.last()?;
    if time <= first.time {
        return Some(first.value);
    }
    if time >= last.time {
        return Some(last.value);
    }
    let i = keys.partition_point(|k| k.time <= time) - 1;
    let a = &keys[i];
    let b = &keys[i + 1];
    let span = b.time - a.time;
    if span <= 0.0 {
        return Some(b.value);
    }
    let s = (time - a.time) / span;
    Some(match a.interpolation {
        m if m == interpolation_value("Constant") => a.value,
        m if m == interpolation_value("Linear") => a.value + (b.value - a.value) * s,
        _ => {
            let m0 = a.right_tangent.unwrap_or(0.0);
            let m1 = b.left_tangent.unwrap_or(0.0);
            let s2 = s * s;
            let s3 = s2 * s;
            let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
            let h10 = s3 - 2.0 * s2 + s;
            let h01 = -2.0 * s3 + 3.0 * s2;
            let h11 = s3 - s2;
            h00 * a.value + h10 * span * m0 + h01 * b.value + h11 * span * m1
        }
    })
}

fn insert_key(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = key_arg(a, 0)?;
    let (added, index) = with_world(lua, |w| {
        let keys = w.float_curves.keys_mut(this);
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
        let len = w.float_curves.len(this);
        if start < 1 || start as usize > len || count < 1 {
            return 0;
        }
        let from = start as usize - 1;
        let to = (from + count as usize).min(len);
        let mut keys = w.float_curves.get(this).to_vec();
        keys.drain(from..to);
        w.float_curves.keep(this, keys);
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
            return Err(ScriptError("Unable to cast value to FloatCurveKey".into()));
        };
        let Some(key) = crate::runtime::ctx::args::borrow_clone::<LFloatCurveKey>(&ud) else {
            return Err(ScriptError("Unable to cast value to FloatCurveKey".into()));
        };
        incoming.push(key.0);
    }
    // Creator Hub: sorted by time first, then keys at duplicated times are
    // removed stably. A stable sort keeps the caller's order among equal
    // times; the later key replaces the earlier one, as InsertKey does
    // (Inference: the page does not say which duplicate survives).
    incoming.sort_by(|a, b| a.time.total_cmp(&b.time));
    let mut keys: Vec<FloatKey> = Vec::with_capacity(incoming.len());
    for key in incoming {
        match keys.last_mut() {
            Some(last) if last.time == key.time => *last = key,
            _ => keys.push(key),
        }
    }
    let count = keys.len();
    with_world(lua, |w| w.float_curves.keep(this, keys));
    Outcome::ret(lua, count as i32)
}
