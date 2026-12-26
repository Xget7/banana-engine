use crate::api::methods::warn;
use crate::characters_area::AT;
use glam::{Mat3, Quat, Vec3};
use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::{CFrame, Color3, UDim, UDim2, Value, Vector2, Vector3};
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::runtime::ctx::args::{Args, borrow_clone, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::float_curve::interpolation_value;
use crate::types::value_curve::{LValueCurveKey, ValueKey, curve_value, type_name};

#[derive(Debug, Default)]
pub(crate) struct ValueCurves {
    keys: FxHashMap<InstanceId, Vec<ValueKey>>,
}

impl ValueCurves {
    pub(crate) fn get(&self, curve: InstanceId) -> &[ValueKey] {
        self.keys.get(&curve).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn len(&self, curve: InstanceId) -> usize {
        self.keys.get(&curve).map_or(0, Vec::len)
    }

    fn keys_mut(&mut self, curve: InstanceId) -> &mut Vec<ValueKey> {
        self.keys.entry(curve).or_default()
    }

    pub(crate) fn keep(&mut self, curve: InstanceId, keys: Vec<ValueKey>) {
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
        ("ValueCurve", "GetKeyAtIndex") => get_key_at_index,
        ("ValueCurve", "GetKeyIndicesAtTime") => get_key_indices_at_time,
        ("ValueCurve", "GetKeys") => get_keys,
        ("ValueCurve", "GetValueAtTime") => get_value_at_time,
        ("ValueCurve", "InsertKey") => insert_key,
        ("ValueCurve", "InsertKeyValue") => insert_key_value,
        ("ValueCurve", "RemoveKeyAtIndex") => remove_key_at_index,
        ("ValueCurve", "SetKeys") => set_keys,
        _ => return None,
    })
}

fn index_arg(a: &Args, i: usize) -> ApiResult<i32> {
    Ok(rook_types::int32(a.number(i)?))
}

fn time_arg(a: &Args, i: usize) -> ApiResult<f64> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        v => number_of(v).ok_or_else(|| a.cast_error(i, "float")),
    }
}

fn key_arg(a: &Args, i: usize) -> ApiResult<ValueKey> {
    Ok(a.userdata::<LValueCurveKey>(i, "ValueCurveKey")?.0)
}

fn result_pair(lua: &Lua, added: bool, index: i32) -> ApiResult<Outcome> {
    let table = lua.create_table_with_capacity(2, 0)?;
    table.raw_set(1, added)?;
    table.raw_set(2, index)?;
    Outcome::ret(lua, table)
}

enum Refusal {
    Untyped,
    Mismatch(String),
}

fn insert(keys: &mut Vec<ValueKey>, key: ValueKey, method: &str) -> Result<(bool, i32), Refusal> {
    let Some(existing) = keys.first() else {
        return Err(Refusal::Untyped);
    };
    if type_name(&existing.value) != type_name(&key.value) {
        return Err(Refusal::Mismatch(mismatch_message(method, existing, &key)));
    }
    let at = keys.partition_point(|k| k.time < key.time);
    if keys.get(at).is_some_and(|k| k.time == key.time) {
        keys[at] = key;
        Ok((false, at as i32 + 1))
    } else {
        keys.insert(at, key);
        Ok((true, at as i32 + 1))
    }
}

fn mismatch_message(method: &str, curve: &ValueKey, given: &ValueKey) -> String {
    format!(
        "ValueCurve:{method}: cannot insert {} value into a curve of {} values",
        type_name(&given.value),
        type_name(&curve.value)
    )
}

fn empty_pair(lua: &Lua) -> ApiResult<Outcome> {
    Outcome::ret(lua, lua.create_table()?)
}

fn insert_result(lua: &Lua, this: InstanceId, key: ValueKey, method: &str) -> ApiResult<Outcome> {
    let result = with_world(lua, |w| {
        if w.area[AT].value_curves.get(this).is_empty() {
            return Err(Refusal::Untyped);
        }
        insert(w.area[AT].value_curves.keys_mut(this), key, method)
    });
    match result {
        Ok((added, index)) => result_pair(lua, added, index),
        Err(Refusal::Mismatch(message)) => {
            warn(lua, message);
            result_pair(lua, false, -1)
        }
        Err(Refusal::Untyped) => empty_pair(lua),
    }
}

fn insert_key(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = key_arg(a, 0)?;
    insert_result(lua, this, key, "InsertKey")
}

fn insert_key_value(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = time_arg(a, 0)?;
    let value = curve_value(a.get(1)).map_err(ScriptError::from)?;
    let interpolation = match a.get(2) {
        LuaValue::Nil => interpolation_value("Constant"),
        _ => a.enum_value(lua, 2, "KeyInterpolationMode")?,
    };
    let key = ValueKey {
        time,
        value,
        interpolation,
        left_tangent: None,
        right_tangent: None,
    };
    insert_result(lua, this, key, "InsertKeyValue")
}

fn get_key_at_index(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = index_arg(a, 0)?;
    let key = with_world(lua, |w| {
        let keys = w.area[AT].value_curves.get(this);
        if keys.is_empty() {
            return Some(ValueKey {
                time: 0.0,
                value: None,
                interpolation: interpolation_value("Constant"),
                left_tangent: None,
                right_tangent: None,
            });
        }
        if index < 1 || index as usize > keys.len() {
            return None;
        }
        Some(keys[index as usize - 1].clone())
    });
    let Some(key) = key else {
        return Err(ScriptError(
            "ValueCurve:GetKeyAtIndex index out of range".into(),
        ));
    };
    Outcome::ret(lua, LValueCurveKey(key))
}

fn get_key_indices_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = time_arg(a, 0)?;
    let indices = with_world(lua, |w| {
        let keys = w.area[AT].value_curves.get(this);
        if keys.is_empty() {
            return None;
        }
        let len = keys.len();
        let before = keys
            .iter()
            .rposition(|k| k.time <= time)
            .map_or(len.min(1), |i| i + 1);
        let after = keys
            .iter()
            .position(|k| k.time >= time)
            .map_or(len, |i| i + 1);
        Some((before, after))
    });
    let table = match indices {
        Some((before, after)) => {
            let table = lua.create_table_with_capacity(2, 0)?;
            table.raw_set(1, before)?;
            table.raw_set(2, after)?;
            table
        }
        None => lua.create_table()?,
    };
    Outcome::ret(lua, table)
}

fn get_keys(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let keys = with_world(lua, |w| w.area[AT].value_curves.get(this).to_vec());
    let table = lua.create_table_with_capacity(keys.len(), 0)?;
    for (index, key) in keys.into_iter().enumerate() {
        table.raw_set(index + 1, LValueCurveKey(key))?;
    }
    Outcome::ret(lua, table)
}

fn get_value_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = time_arg(a, 0)?;
    let value = with_world(lua, |w| sample(w.area[AT].value_curves.get(this), time));
    match value {
        Some(v) => Outcome::ret(lua, crate::runtime::ctx::convert::to_lua(lua, &v, None)?),
        None => Outcome::ret(lua, LuaValue::Nil),
    }
}

fn remove_key_at_index(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let start = index_arg(a, 0)?;
    let count = match a.opt_number(1)? {
        Some(n) => rook_types::int32(n),
        None => 1,
    };
    let removed = with_world(lua, |w| {
        let len = w.area[AT].value_curves.len(this);
        if start < 1 || start as usize > len || count < 1 {
            return 0;
        }
        let from = start as usize - 1;
        let to = (from + count as usize).min(len);
        let mut keys = w.area[AT].value_curves.get(this).to_vec();
        keys.drain(from..to);
        w.area[AT].value_curves.keep(this, keys);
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
            return Err(ScriptError("Unable to cast value to ValueCurveKey".into()));
        };
        let Some(key) = borrow_clone::<LValueCurveKey>(&ud) else {
            return Err(ScriptError("Unable to cast value to ValueCurveKey".into()));
        };
        incoming.push(key.0);
    }
    incoming.sort_by(|a, b| a.time.total_cmp(&b.time));
    let mut keys: Vec<ValueKey> = Vec::with_capacity(incoming.len());
    for key in incoming {
        match keys.last_mut() {
            Some(last) if last.time == key.time => *last = key,
            _ => keys.push(key),
        }
    }
    let existing = with_world(lua, |w| w.area[AT].value_curves.get(this).first().cloned());
    if existing.is_none() && !keys.is_empty() {
        return Outcome::ret(lua, 0);
    }
    let mismatch = match (&existing, keys.first()) {
        (Some(existing), Some(first)) if type_name(&existing.value) != type_name(&first.value) => {
            Some(format!(
                "ValueCurve:SetKeys: cannot set {} values on a curve of {} values",
                type_name(&first.value),
                type_name(&existing.value)
            ))
        }
        _ => keys.windows(2).find_map(|pair| {
            (type_name(&pair[0].value) != type_name(&pair[1].value)).then(|| {
                format!(
                    "ValueCurve:SetKeys: cannot mix {} and {} values in one curve",
                    type_name(&pair[0].value),
                    type_name(&pair[1].value)
                )
            })
        }),
    };
    if let Some(message) = mismatch {
        warn(lua, message);
        return Outcome::ret(lua, 0);
    }
    let count = keys.len();
    with_world(lua, |w| w.area[AT].value_curves.keep(this, keys));
    Outcome::ret(lua, count as i32)
}

#[derive(Clone, Copy)]
enum Mode {
    Linear,
    Cubic { m0: f64, m1: f64, span: f64 },
}

fn blend(t0: f64, t1: f64, s: f64, mode: Mode) -> f64 {
    match mode {
        Mode::Linear => t0 + (t1 - t0) * s,
        Mode::Cubic { m0, m1, span } => {
            let s2 = s * s;
            let s3 = s2 * s;
            let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
            let h10 = s3 - 2.0 * s2 + s;
            let h01 = -2.0 * s3 + 3.0 * s2;
            let h11 = s3 - s2;
            h00 * t0 + h10 * span * m0 + h01 * t1 + h11 * span * m1
        }
    }
}

fn interpolate(a: &Value, b: &Value, s: f64, mode: Mode) -> Option<Value> {
    let v = |a: f64, b: f64| blend(a, b, s, mode);
    Some(match (a, b) {
        (Value::Float64(a), Value::Float64(b)) => Value::Float64(v(*a, *b)),
        (Value::Float32(a), Value::Float32(b)) => {
            Value::Float32(v(f64::from(*a), f64::from(*b)) as f32)
        }
        (Value::Int32(a), Value::Int32(b)) => {
            Value::Int32(rook_types::int32(v(f64::from(*a), f64::from(*b))))
        }
        (Value::Int64(a), Value::Int64(b)) => Value::Int64(v(*a as f64, *b as f64) as i64),
        (Value::Vector2(a), Value::Vector2(b)) => Value::Vector2(Vector2::new(
            v(a.x().into(), b.x().into()) as f32,
            v(a.y().into(), b.y().into()) as f32,
        )),
        (Value::Vector3(a), Value::Vector3(b)) => Value::Vector3(Vector3::new(
            v(a.x().into(), b.x().into()) as f32,
            v(a.y().into(), b.y().into()) as f32,
            v(a.z().into(), b.z().into()) as f32,
        )),
        (Value::CFrame(a), Value::CFrame(b)) => {
            let position = Vec3::new(
                v(a.position.x.into(), b.position.x.into()) as f32,
                v(a.position.y.into(), b.position.y.into()) as f32,
                v(a.position.z.into(), b.position.z.into()) as f32,
            );
            let rotation =
                Quat::from_mat3(&a.rotation).slerp(Quat::from_mat3(&b.rotation), s as f32);
            Value::CFrame(CFrame {
                position,
                rotation: Mat3::from_quat(rotation),
            })
        }
        (Value::Color3(a), Value::Color3(b)) => Value::Color3(Color3::new(
            v(a.r.into(), b.r.into()) as f32,
            v(a.g.into(), b.g.into()) as f32,
            v(a.b.into(), b.b.into()) as f32,
        )),
        (Value::UDim(a), Value::UDim(b)) => Value::UDim(UDim::new(
            v(a.scale.into(), b.scale.into()) as f32,
            rook_types::int32(v(a.offset.into(), b.offset.into())),
        )),
        (Value::UDim2(a), Value::UDim2(b)) => Value::UDim2(UDim2::new(
            v(a.x.scale.into(), b.x.scale.into()) as f32,
            rook_types::int32(v(a.x.offset.into(), b.x.offset.into())),
            v(a.y.scale.into(), b.y.scale.into()) as f32,
            rook_types::int32(v(a.y.offset.into(), b.y.offset.into())),
        )),
        (Value::NumberRange(a), Value::NumberRange(b)) => {
            Value::NumberRange(rbx_types::NumberRange::new(
                v(a.min.into(), b.min.into()) as f32,
                v(a.max.into(), b.max.into()) as f32,
            ))
        }
        (Value::Rect(a), Value::Rect(b)) => Value::Rect(rbx_types::Rect::new(
            rbx_types::Vector2::new(
                v(a.min.x.into(), b.min.x.into()) as f32,
                v(a.min.y.into(), b.min.y.into()) as f32,
            ),
            rbx_types::Vector2::new(
                v(a.max.x.into(), b.max.x.into()) as f32,
                v(a.max.y.into(), b.max.y.into()) as f32,
            ),
        )),
        _ => return None,
    })
}

pub(super) fn sample(keys: &[ValueKey], time: f64) -> Option<Value> {
    if time.is_nan() {
        return None;
    }
    let first = keys.first()?;
    let last = keys.last()?;
    if time <= first.time {
        return first.value.clone();
    }
    if time >= last.time {
        return last.value.clone();
    }
    let i = keys.partition_point(|k| k.time <= time) - 1;
    let a = &keys[i];
    let b = &keys[i + 1];
    let span = b.time - a.time;
    if span <= 0.0 {
        return b.value.clone();
    }
    let s = (time - a.time) / span;
    let mode = match a.interpolation {
        m if m == interpolation_value("Linear") => Mode::Linear,
        m if m == interpolation_value("Cubic") => Mode::Cubic {
            m0: a.right_tangent.unwrap_or(0.0),
            m1: b.left_tangent.unwrap_or(0.0),
            span,
        },
        _ => return a.value.clone(),
    };
    match (&a.value, &b.value) {
        (Some(left), Some(right)) => {
            interpolate(left, right, s, mode).or_else(|| Some(left.clone()))
        }
        _ => a.value.clone(),
    }
}

pub(crate) fn curve_type(keys: &[ValueKey]) -> &'static str {
    keys.first().map_or("nil", |k| type_name(&k.value))
}
