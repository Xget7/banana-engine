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
use rook_dom::{Dom, InstanceId};
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::runtime::ctx::args::{Args, cast_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::float_curve::{FloatKey, LFloatCurveKey, interpolation_value};

const VALUES_AND_TIMES_VERSION: u32 = 2;
const VALUES_AND_TIMES_TRAILER: u32 = 1;
const VALUES_AND_TIMES_TICKS_PER_SECOND: f32 = 2400.0;
const SET_KEYS_MIN_TIME_GAP: f64 = 1.0 / 2400.0;
const VALUES_AND_TIMES_HEADER_BYTES: usize = 8;
const VALUES_AND_TIMES_TRAILER_BYTES: usize = 8;
const VALUES_AND_TIMES_RECORD_BYTES: usize = 14;
const VALUES_AND_TIMES_TIME_BYTES: usize = 4;
const MAX_VALUES_AND_TIMES_KEYS: usize = 1_000_000;

/// Every FloatCurve's keys, by instance, always sorted by ascending time
/// with no two keys at the same time.
#[derive(Debug, Default)]
pub(crate) struct FloatCurves {
    keys: FxHashMap<InstanceId, Vec<FloatKey>>,
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let field = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([field[0], field[1], field[2], field[3]]))
}

fn read_f32(bytes: &[u8], at: usize) -> Option<f32> {
    let field = bytes.get(at..at.checked_add(4)?)?;
    Some(f32::from_le_bytes([field[0], field[1], field[2], field[3]]))
}

fn time_to_tick(time: f64) -> Option<i32> {
    let time = time as f32;
    if !time.is_finite() {
        return None;
    }
    let rounded = (f64::from(time) * f64::from(VALUES_AND_TIMES_TICKS_PER_SECOND)).round();
    if !rounded.is_finite() || rounded < f64::from(i32::MIN) || rounded > f64::from(i32::MAX) {
        return None;
    }
    Some(rounded as i32)
}

fn tick_to_time(tick: i32) -> f64 {
    f64::from(tick as f32 / VALUES_AND_TIMES_TICKS_PER_SECOND)
}

fn quantize_time(time: f64) -> Option<f64> {
    time_to_tick(time).map(tick_to_time)
}

pub(crate) fn decode_values_and_times(bytes: &[u8]) -> Option<Vec<FloatKey>> {
    if bytes.len() < VALUES_AND_TIMES_HEADER_BYTES + VALUES_AND_TIMES_TRAILER_BYTES {
        return None;
    }
    if read_u32(bytes, 0)? != VALUES_AND_TIMES_VERSION {
        return None;
    }
    let count = read_u32(bytes, 4)? as usize;
    if count > MAX_VALUES_AND_TIMES_KEYS {
        return None;
    }
    let body = count
        .checked_mul(VALUES_AND_TIMES_RECORD_BYTES)?
        .checked_add(
            count
                .checked_mul(VALUES_AND_TIMES_TIME_BYTES)?
                .checked_add(VALUES_AND_TIMES_HEADER_BYTES + VALUES_AND_TIMES_TRAILER_BYTES)?,
        )?;
    if bytes.len() != body {
        return None;
    }
    let trailer = VALUES_AND_TIMES_HEADER_BYTES
        .checked_add(count.checked_mul(VALUES_AND_TIMES_RECORD_BYTES)?)?;
    if read_u32(bytes, trailer)? != VALUES_AND_TIMES_TRAILER {
        return None;
    }
    if read_u32(bytes, trailer + 4)? as usize != count {
        return None;
    }
    let constant = interpolation_value("Constant");
    let linear = interpolation_value("Linear");
    let cubic = interpolation_value("Cubic");
    let times_at = trailer + VALUES_AND_TIMES_TRAILER_BYTES;
    let mut keys = Vec::with_capacity(count);
    let mut previous_tick = None;
    for index in 0..count {
        let record =
            VALUES_AND_TIMES_HEADER_BYTES + index.checked_mul(VALUES_AND_TIMES_RECORD_BYTES)?;
        let interpolation = u32::from(*bytes.get(record)?);
        if interpolation != constant && interpolation != linear && interpolation != cubic {
            return None;
        }
        let flags = *bytes.get(record + 1)?;
        if flags & !3 != 0 {
            return None;
        }
        let value = read_f32(bytes, record + 2)? as f64;
        let left = read_f32(bytes, record + 6)? as f64;
        let right = read_f32(bytes, record + 10)? as f64;
        let tick = read_u32(
            bytes,
            times_at.checked_add(index.checked_mul(VALUES_AND_TIMES_TIME_BYTES)?)?,
        )? as i32;
        if previous_tick.is_some_and(|previous| tick <= previous) {
            return None;
        }
        previous_tick = Some(tick);
        keys.push(FloatKey {
            time: tick_to_time(tick),
            value,
            interpolation,
            left_tangent: (flags & 1 != 0).then_some(left),
            right_tangent: (flags & 2 != 0).then_some(right),
            sampling_left_tangent: Some(left),
            sampling_right_tangent: Some(right),
        });
    }
    Some(keys)
}

pub(crate) fn encode_values_and_times(keys: &[FloatKey]) -> Option<Vec<u8>> {
    if keys.len() > MAX_VALUES_AND_TIMES_KEYS {
        return None;
    }
    let count = keys.len();
    let size = count
        .checked_mul(VALUES_AND_TIMES_RECORD_BYTES)?
        .checked_add(
            count
                .checked_mul(VALUES_AND_TIMES_TIME_BYTES)?
                .checked_add(VALUES_AND_TIMES_HEADER_BYTES + VALUES_AND_TIMES_TRAILER_BYTES)?,
        )?;
    let constant = interpolation_value("Constant");
    let linear = interpolation_value("Linear");
    let cubic = interpolation_value("Cubic");
    let mut bytes = Vec::with_capacity(size);
    bytes.extend_from_slice(&VALUES_AND_TIMES_VERSION.to_le_bytes());
    bytes.extend_from_slice(&(count as u32).to_le_bytes());
    let mut ticks = Vec::with_capacity(count);
    let mut previous_tick = None;
    for key in keys {
        if key.interpolation != constant
            && key.interpolation != linear
            && key.interpolation != cubic
        {
            return None;
        }
        let tick = time_to_tick(key.time)?;
        if previous_tick.is_some_and(|previous| tick <= previous) {
            return None;
        }
        previous_tick = Some(tick);
        let value = key.value as f32;
        let left = key
            .sampling_left_tangent
            .or(key.left_tangent)
            .unwrap_or(0.0) as f32;
        let right = key
            .sampling_right_tangent
            .or(key.right_tangent)
            .unwrap_or(0.0) as f32;
        if !value.is_finite() || !left.is_finite() || !right.is_finite() {
            return None;
        }
        let mut flags = 0u8;
        if key.left_tangent.is_some() {
            flags |= 1;
        }
        if key.right_tangent.is_some() {
            flags |= 2;
        }
        bytes.push(key.interpolation as u8);
        bytes.push(flags);
        bytes.extend_from_slice(&value.to_le_bytes());
        bytes.extend_from_slice(&left.to_le_bytes());
        bytes.extend_from_slice(&right.to_le_bytes());
        ticks.push(tick);
    }
    bytes.extend_from_slice(&VALUES_AND_TIMES_TRAILER.to_le_bytes());
    bytes.extend_from_slice(&(count as u32).to_le_bytes());
    for tick in ticks {
        bytes.extend_from_slice(&(tick as u32).to_le_bytes());
    }
    Some(bytes)
}

impl FloatCurves {
    pub(crate) fn loaded(dom: &Dom) -> Self {
        let mut curves = Self::default();
        curves.load_dom(dom, dom.children(dom.root()));
        curves
    }

    pub(crate) fn load_dom(&mut self, dom: &Dom, roots: &[InstanceId]) {
        let mut stack = roots.to_vec();
        while let Some(id) = stack.pop() {
            if dom.is_destroyed(id) {
                continue;
            }
            if dom.is_a(id, "FloatCurve")
                && let Some(bytes) = dom.binary_property(id, "ValuesAndTimes")
                && let Some(keys) = decode_values_and_times(&bytes)
                && !keys.is_empty()
            {
                self.keys.insert(id, keys);
            }
            stack.extend(dom.children(id).iter().copied());
        }
    }

    pub(crate) fn get(&self, curve: InstanceId) -> &[FloatKey] {
        self.keys.get(&curve).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn len(&self, curve: InstanceId) -> usize {
        self.keys.get(&curve).map_or(0, Vec::len)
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

fn write_back(
    w: &mut crate::runtime::world::World,
    curve: InstanceId,
    keys: Vec<FloatKey>,
    method: &str,
) -> ApiResult<()> {
    let Some(bytes) = encode_values_and_times(&keys) else {
        return Err(ScriptError(format!(
            "FloatCurve:{method}: keys cannot be serialized"
        )));
    };
    w.dom.set_property_by_name(
        curve,
        "ValuesAndTimes",
        rook_types::Value::BinaryString(bytes.into()),
    )?;
    w.float_curves.keep(curve, keys);
    Ok(())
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
        // Measured in Studio Edit 0.751: the message names the class only.
        return Err(ScriptError("FloatCurve index is out of range".into()));
    };
    Outcome::ret(lua, LFloatCurveKey(key))
}

fn get_key_indices_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = a.number(0)?;
    let (before, after) = with_world(lua, |w| {
        let keys = w.float_curves.get(this);
        let len = keys.len();
        // Measured in Studio Edit 0.751: an empty curve returns {0, 0} and a
        // single key {1, 1}. Otherwise both indices name the 1-based segment
        // that brackets time: the last key at or before it (at least the
        // first, and never past the last segment) and the key after that.
        // Creator Hub's prose instead describes the keys themselves, which
        // disagrees with Studio at an exact key time and past the last key.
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
    // A NaN time is unordered against every key, so no segment brackets it
    // (Inference: creator-docs does not define a NaN time).
    if time.is_nan() {
        return None;
    }
    // A NaN key time is unordered data: InsertKey keeps it at the front and
    // SetKeys' total order puts it at an end, so trimming the ends leaves the
    // ordered keys (Inference: invalid data is not bracketed).
    let start = keys.iter().take_while(|k| k.time.is_nan()).count();
    let end = keys.len() - keys.iter().rev().take_while(|k| k.time.is_nan()).count();
    let keys = keys.get(start..end)?;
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
            let t = time as f32;
            let at = a.time as f32;
            let bt = b.time as f32;
            let span = bt - at;
            let s = (t - at) / span;
            let m0 = a.sampling_right_tangent.or(a.right_tangent).unwrap_or(0.0) as f32;
            let m1 = b.sampling_left_tangent.or(b.left_tangent).unwrap_or(0.0) as f32;
            let s2 = s * s;
            let s3 = s2 * s;
            let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
            let h10 = s3 - 2.0 * s2 + s;
            let h01 = -2.0 * s3 + 3.0 * s2;
            let h11 = s3 - s2;
            (h00 * a.value as f32 + h10 * span * m0 + h01 * b.value as f32 + h11 * span * m1) as f64
        }
    })
}

fn insert_key(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let mut key = key_arg(a, 0)?;
    if let Some(time) = quantize_time(key.time) {
        key.time = time;
    }
    let (added, index) = with_world(lua, |w| -> ApiResult<(bool, usize)> {
        let mut keys = w.float_curves.get(this).to_vec();
        let at = keys.partition_point(|k| k.time < key.time);
        let result = if keys.get(at).is_some_and(|k| k.time == key.time) {
            keys[at] = key;
            (false, at)
        } else {
            keys.insert(at, key);
            (true, at)
        };
        write_back(w, this, keys, "InsertKey")?;
        Ok(result)
    })?;
    // Measured in Studio Edit 0.751: the index is 0-based even though
    // GetKeyAtIndex takes a 1-based index.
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
    let removed = with_world(lua, |w| -> ApiResult<usize> {
        let len = w.float_curves.len(this);
        if start < 1 || start as usize > len || count < 1 {
            return Ok(0);
        }
        let from = start as usize - 1;
        let to = (from + count as usize).min(len);
        let mut keys = w.float_curves.get(this).to_vec();
        keys.drain(from..to);
        let removed = to - from;
        write_back(w, this, keys, "RemoveKeyAtIndex")?;
        Ok(removed)
    })?;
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
    let mut incoming = Vec::new();
    for value in list.sequence_values::<LuaValue>() {
        let LuaValue::UserData(ud) = value? else {
            return Err(ScriptError("Variant cast failed".into()));
        };
        let Some(key) = crate::runtime::ctx::args::borrow_clone::<LFloatCurveKey>(&ud) else {
            return Err(ScriptError("Variant cast failed".into()));
        };
        incoming.push(key.0);
    }
    incoming.sort_by(|a, b| a.time.total_cmp(&b.time));
    let mut keys: Vec<FloatKey> = Vec::with_capacity(incoming.len());
    let mut previous_time = None;
    for mut key in incoming {
        if previous_time.is_some_and(|previous| key.time - previous <= SET_KEYS_MIN_TIME_GAP) {
            continue;
        }
        previous_time = Some(key.time);
        if let Some(time) = quantize_time(key.time) {
            key.time = time;
        }
        keys.push(key);
    }
    let count = keys.len();
    with_world(lua, |w| write_back(w, this, keys, "SetKeys"))?;
    Outcome::ret(lua, count as i32)
}
