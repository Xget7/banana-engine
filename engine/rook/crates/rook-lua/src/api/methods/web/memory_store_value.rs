//! MemoryStore values, limits and argument rules shared by its data
//! structures. Stored values are owned JSON data (the same conversion the
//! service documents as `Unable to convert value to json`), which gives
//! copy isolation from Lua tables and deterministic serialized sizes.

use std::cmp::Ordering;

use mlua::{Function, Lua, MultiValue, Table, Value as LuaValue};
use serde_json::{Map, Number, Value as Json};

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError};

pub(super) const CLIENT_DENIED: &str = "MemoryStoreService must be called from a Server.";
pub(super) const VALUE_NOT_JSON: &str = "InvalidRequest: Unable to convert value to json.";
pub(super) const SORT_KEY_INVALID: &str =
    "InvalidRequest: Unable to convert sortKey to a valid number or string.";
pub(super) const VALUE_TOO_LARGE: &str = "ItemValueSizeTooLarge: The item value size is too large.";
pub(super) const EXPIRATION_INVALID: &str =
    "InvalidExpirationTime: The field 'expiration' time must be between 0 and 3,888,000.";
const TRANSFORM_FAILED: &str = "TransformCallbackFailed: Failed to invoke transformation function.";
const UPDATE_CONFLICT: &str = "UpdateConflict: Exceeded max number of retries.";
const UPDATE_ATTEMPTS: usize = 6;

const TRANSFORMING: &str = r#"
local pcall, error, pack, unpack, attempts, failed, conflict = ...
return function(transform, read, write)
    local function apply(ok, ...)
        if not ok then
            error(failed, 0)
        end
        return write(...)
    end
    for _ = 1, attempts do
        local results = pack(apply(pcall(transform, read())))
        if results[1] then
            return unpack(results, 2, results.n)
        end
    end
    error(conflict, 0)
end
"#;

pub(super) fn transforming(
    lua: &Lua,
    transform: Function,
    read: Function,
    write: Function,
) -> ApiResult<Outcome> {
    let driver = match lua.named_registry_value::<Option<Function>>("rook.memory_transforming")? {
        Some(driver) => driver,
        None => {
            let globals = lua.globals();
            let table: Table = globals.get("table")?;
            let driver: Function = lua.load(TRANSFORMING).set_name("=[rook]").call((
                globals.get::<Function>("pcall")?,
                globals.get::<Function>("error")?,
                table.get::<Function>("pack")?,
                table.get::<Function>("unpack")?,
                UPDATE_ATTEMPTS,
                TRANSFORM_FAILED,
                UPDATE_CONFLICT,
            ))?;
            lua.set_named_registry_value("rook.memory_transforming", driver.clone())?;
            driver
        }
    };
    Ok(Outcome::Call(
        driver,
        MultiValue::from_vec(vec![
            LuaValue::Function(transform),
            LuaValue::Function(read),
            LuaValue::Function(write),
        ]),
    ))
}

pub(super) const ITEMS_INVALID: &str =
    "InvalidRequest: Invalid value for max number of items to get.";
pub(super) const BOUND_EMPTY: &str = "InternalError: Unknown Error.";

pub(super) const MAX_KEY_CHARS: usize = 128;
pub(super) const MAX_EXPIRATION_SECONDS: i64 = 3_888_000;
pub(super) const MAX_VALUE_BYTES: usize = 32 * 1024;
const MAX_VALUE_DEPTH: usize = 100;

/// The scheduler clock uses the same boundary tolerance as timers, so a
/// fixed-step run reaching exactly `expires_at` sees the item expire.
const CLOCK_EPSILON: f64 = 1e-9;

pub(super) fn reached(now: f64, at: f64) -> bool {
    now + CLOCK_EPSILON >= at
}

pub(super) fn invalid(reason: impl AsRef<str>) -> ScriptError {
    ScriptError(format!("InvalidRequest: {}", reason.as_ref()))
}

/// A sorted map sort key: finite numbers sort before strings, and items
/// without a sort key sort after both (creator-docs MemoryStoreSortedMap).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum SortKey {
    Number(f64),
    Text(String),
}

impl SortKey {
    pub(super) fn to_lua(&self, lua: &Lua) -> ApiResult<LuaValue> {
        Ok(match self {
            Self::Number(n) => LuaValue::Number(*n),
            Self::Text(s) => LuaValue::String(lua.create_string(s)?),
        })
    }
}

fn sort_class(key: Option<&SortKey>) -> u8 {
    match key {
        Some(SortKey::Number(_)) => 0,
        Some(SortKey::Text(_)) => 1,
        None => 2,
    }
}

pub(super) fn compare_sort_keys(a: Option<&SortKey>, b: Option<&SortKey>) -> Ordering {
    match (a, b) {
        (Some(SortKey::Number(x)), Some(SortKey::Number(y))) => {
            x.partial_cmp(y).unwrap_or(Ordering::Equal)
        }
        (Some(SortKey::Text(x)), Some(SortKey::Text(y))) => x.cmp(y),
        _ => sort_class(a).cmp(&sort_class(b)),
    }
}

pub(super) fn compare_items(
    a_key: &str,
    a_sort: Option<&SortKey>,
    b_key: &str,
    b_sort: Option<&SortKey>,
) -> Ordering {
    compare_sort_keys(a_sort, b_sort).then_with(|| a_key.cmp(b_key))
}

fn value_error() -> ScriptError {
    ScriptError(VALUE_NOT_JSON.into())
}

fn take(left: &mut usize, bytes: usize) -> ApiResult<()> {
    *left = left
        .checked_sub(bytes)
        .ok_or_else(|| ScriptError(VALUE_TOO_LARGE.into()))?;
    Ok(())
}

fn json_from_lua(value: &LuaValue, depth: usize, left: &mut usize) -> ApiResult<Json> {
    if depth > MAX_VALUE_DEPTH {
        return Err(value_error());
    }
    take(left, 1)?;
    Ok(match value {
        LuaValue::Nil => Json::Null,
        LuaValue::Boolean(b) => Json::Bool(*b),
        LuaValue::Integer(i) => Json::Number(Number::from(*i)),
        LuaValue::Number(n) => Number::from_f64(*n)
            .map(Json::Number)
            .ok_or_else(value_error)?,
        LuaValue::String(s) => {
            let bytes = s.as_bytes();
            let text = std::str::from_utf8(&bytes).map_err(|_| value_error())?;
            take(left, text.len() + 1)?;
            Json::String(text.to_owned())
        }
        LuaValue::Table(t) => {
            take(left, 1)?;
            let len = t.raw_len();
            if len > 0 || t.is_empty() {
                let mut items = Vec::with_capacity(len);
                for i in 1..=len {
                    let item: LuaValue = t.raw_get(i).map_err(|_| value_error())?;
                    items.push(json_from_lua(&item, depth + 1, left)?);
                }
                Json::Array(items)
            } else {
                let mut map = Map::new();
                for pair in t.clone().pairs::<LuaValue, LuaValue>() {
                    let (key, item) = pair.map_err(|_| value_error())?;
                    let key = object_key(&key)?;
                    take(left, key.len() + 3)?;
                    map.insert(key, json_from_lua(&item, depth + 1, left)?);
                }
                Json::Object(map)
            }
        }
        _ => return Err(value_error()),
    })
}

fn object_key(key: &LuaValue) -> ApiResult<String> {
    match key {
        LuaValue::String(s) => {
            let bytes = s.as_bytes();
            std::str::from_utf8(&bytes)
                .map(str::to_owned)
                .map_err(|_| value_error())
        }
        LuaValue::Integer(i) => Ok(i.to_string()),
        LuaValue::Number(n) if n.is_finite() => Ok(rook_types::int64(*n).to_string()),
        _ => Err(value_error()),
    }
}

/// Convert one Lua value into owned JSON-compatible storage, rejecting
/// nil at the root and values JSON cannot hold (cycles hit the depth cap).
pub(super) fn value_from_lua(value: &LuaValue) -> ApiResult<Json> {
    if value.is_nil() {
        return Err(value_error());
    }
    json_from_lua(value, 0, &mut { MAX_VALUE_BYTES })
}

/// Convert and enforce the 32 KB item value limit (Approximation: measured
/// on compact JSON bytes including string escaping).
pub(super) fn checked_value(value: &LuaValue) -> ApiResult<Json> {
    let json = value_from_lua(value)?;
    let Ok(serialized) = serde_json::to_vec(&json) else {
        return Err(ScriptError(VALUE_NOT_JSON.into()));
    };
    if serialized.len() > MAX_VALUE_BYTES {
        return Err(ScriptError(VALUE_TOO_LARGE.into()));
    }
    Ok(json)
}

pub(super) fn value_to_lua(lua: &Lua, value: &Json) -> ApiResult<LuaValue> {
    Ok(match value {
        Json::Null => LuaValue::Nil,
        Json::Bool(b) => LuaValue::Boolean(*b),
        Json::Number(n) => LuaValue::Number(n.as_f64().unwrap_or(0.0)),
        Json::String(s) => LuaValue::String(lua.create_string(s)?),
        Json::Array(items) => {
            let table = lua.create_table()?;
            for (i, item) in items.iter().enumerate() {
                let v = value_to_lua(lua, item)?;
                if !v.is_nil() {
                    table.raw_set(i + 1, v)?;
                }
            }
            LuaValue::Table(table)
        }
        Json::Object(map) => {
            let table = lua.create_table()?;
            for (key, item) in map {
                let v = value_to_lua(lua, item)?;
                if !v.is_nil() {
                    table.raw_set(key.as_str(), v)?;
                }
            }
            LuaValue::Table(table)
        }
    })
}

pub(super) fn sort_key_from_lua(value: &LuaValue) -> ApiResult<Option<SortKey>> {
    match value {
        LuaValue::Nil => Ok(None),
        LuaValue::Integer(i) => Ok(Some(SortKey::Number(*i as f64))),
        LuaValue::Number(n) => {
            if n.is_finite() {
                Ok(Some(SortKey::Number(*n)))
            } else {
                Err(ScriptError(SORT_KEY_INVALID.into()))
            }
        }
        LuaValue::String(s) => {
            let bytes = s.as_bytes();
            let text =
                std::str::from_utf8(&bytes).map_err(|_| ScriptError(SORT_KEY_INVALID.into()))?;
            if text.chars().count() > MAX_KEY_CHARS {
                return Err(ScriptError(
                    "InvalidParameter: The provided parameter is not valid.".into(),
                ));
            }
            Ok(Some(SortKey::Text(text.to_owned())))
        }
        _ => Err(ScriptError(SORT_KEY_INVALID.into())),
    }
}

pub(super) fn sort_key_to_lua(lua: &Lua, key: Option<&SortKey>) -> ApiResult<LuaValue> {
    match key {
        Some(key) => key.to_lua(lua),
        None => Ok(LuaValue::Nil),
    }
}

pub(super) fn key_from_lua(value: &LuaValue) -> ApiResult<String> {
    let LuaValue::String(s) = value else {
        return Err(invalid("key must be a string"));
    };
    let bytes = s.as_bytes();
    let key = std::str::from_utf8(&bytes).map_err(|_| invalid("key must be valid UTF-8"))?;
    checked_key(key.to_owned())
}

fn checked_key(key: String) -> ApiResult<String> {
    if key.is_empty() {
        return Err(invalid("key must not be empty"));
    }
    if key.chars().count() > MAX_KEY_CHARS {
        return Err(ScriptError(
            "InvalidParameter: The provided key is not valid.".into(),
        ));
    }
    Ok(key)
}

pub(super) fn key_arg(a: &Args, i: usize) -> ApiResult<String> {
    checked_key(a.string(i)?)
}

pub(super) fn store_name_arg(a: &Args, i: usize) -> ApiResult<String> {
    a.string(i)
}

pub(super) fn int64_arg(a: &Args, i: usize) -> ApiResult<i64> {
    if a.get(i).is_nil() {
        return Err(a.missing(i));
    }
    let n = a.number(i).map_err(|_| a.cast_error(i, "int64"))?;
    if !n.is_finite() {
        return Err(a.cast_error(i, "int64"));
    }
    Ok(n.trunc() as i64)
}

pub(super) fn expiration_arg(a: &Args, i: usize) -> ApiResult<f64> {
    let seconds = int64_arg(a, i)?;
    if !(0..=MAX_EXPIRATION_SECONDS).contains(&seconds) {
        return Err(ScriptError(EXPIRATION_INVALID.into()));
    }
    Ok(seconds as f64)
}

pub(super) fn opt_int_arg(a: &Args, i: usize, default: i64) -> ApiResult<i64> {
    if a.get(i).is_nil() {
        return Ok(default);
    }
    int64_arg(a, i)
}

pub(super) fn count_arg(a: &Args, i: usize, max: i64, refusal: &str) -> ApiResult<usize> {
    let n = int64_arg(a, i)?;
    if !(1..=max).contains(&n) {
        return Err(ScriptError(refusal.into()));
    }
    Ok(n as usize)
}

pub(super) fn count_outside(max: i64) -> String {
    format!("InvalidParameter: The field count must be between 1 and {max}.")
}

pub(super) fn finite_number_arg(a: &Args, i: usize, default: f64) -> ApiResult<f64> {
    if a.get(i).is_nil() {
        return Ok(default);
    }
    let n = a.number(i)?;
    if !n.is_finite() {
        return Err(invalid("number must be finite"));
    }
    Ok(n)
}

pub(super) fn wait_timeout_arg(a: &Args, i: usize) -> ApiResult<f64> {
    if a.get(i).is_nil() {
        return Ok(-1.0);
    }
    let n = a.number(i)?;
    if !n.is_finite() || (n < 0.0 && n != -1.0) {
        return Err(invalid("waitTimeout must be -1 or non-negative"));
    }
    Ok(n)
}
