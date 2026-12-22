//! Owned JSON conversions for offline storage APIs.
//!
//! DataStore and MessagingService values are copied through JSON-compatible
//! data so Lua tables never alias stored values, and messages delivered to
//! multiple subscribers are independent.

use mlua::{Lua, Value as LuaValue};
use serde_json::{Map, Number, Value as Json};

use crate::runtime::ctx::ApiResult;
use crate::runtime::ctx::args::format_number;

pub(super) const MAX_DEPTH: usize = 100;
const MAX_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum JsonError {
    Unsupported(String),
    InvalidUtf8,
    Cycle,
    NonFinite,
    TooDeep,
    TooLarge,
}

struct Walk {
    within: Vec<usize>,
    left: usize,
}

impl Walk {
    fn within(within: Vec<usize>) -> Self {
        Self {
            within,
            left: MAX_BYTES,
        }
    }

    fn take(&mut self, bytes: usize) -> Result<(), JsonError> {
        self.left = self.left.checked_sub(bytes).ok_or(JsonError::TooLarge)?;
        Ok(())
    }
}

/// The type name Luau's `typeof` reports, for errors that name the value's
/// type (an Instance is `Instance`, a CFrame is `CFrame`).
pub(super) fn lua_type_name(lua: &Lua, value: &LuaValue) -> String {
    if let Ok(typeof_fn) = lua.globals().get::<mlua::Function>("typeof")
        && let Ok(name) = typeof_fn.call::<mlua::LuaString>(value.clone())
    {
        return name.to_string_lossy();
    }
    crate::runtime::ctx::args::type_name(value)
}

pub(super) fn to_json(lua: &Lua, value: &LuaValue) -> Result<Json, JsonError> {
    convert(lua, value, 0, &mut Walk::within(Vec::new()))
}

pub(super) fn to_json_object(lua: &Lua, table: &mlua::Table) -> Result<Json, JsonError> {
    let mut walk = Walk::within(vec![table.to_pointer() as usize]);
    let mut map = Map::new();
    for pair in table.clone().pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair.map_err(|_| JsonError::Unsupported("table".into()))?;
        let key = object_key(lua, &key)?;
        walk.take(key.len() + 3)?;
        map.insert(key, convert(lua, &value, 1, &mut walk)?);
    }
    Ok(Json::Object(map))
}

fn convert(lua: &Lua, value: &LuaValue, depth: usize, walk: &mut Walk) -> Result<Json, JsonError> {
    if depth > MAX_DEPTH {
        return Err(JsonError::TooDeep);
    }
    walk.take(1)?;
    Ok(match value {
        LuaValue::Nil => Json::Null,
        LuaValue::Boolean(b) => Json::Bool(*b),
        LuaValue::Integer(i) => Json::Number(Number::from(*i)),
        LuaValue::Number(n) => {
            let number = Number::from_f64(*n).ok_or(JsonError::NonFinite)?;
            Json::Number(number)
        }
        LuaValue::String(s) => {
            let bytes = s.as_bytes();
            walk.take(bytes.len() + 1)?;
            let text = std::str::from_utf8(&bytes).map_err(|_| JsonError::InvalidUtf8)?;
            Json::String(text.to_owned())
        }
        LuaValue::Table(table) => convert_table(lua, table, depth, walk)?,
        other => {
            return Err(JsonError::Unsupported(lua_type_name(lua, other)));
        }
    })
}

fn convert_table(
    lua: &Lua,
    table: &mlua::Table,
    depth: usize,
    walk: &mut Walk,
) -> Result<Json, JsonError> {
    let address = table.to_pointer() as usize;
    if walk.within.contains(&address) {
        return Err(JsonError::Cycle);
    }
    walk.take(1)?;
    walk.within.push(address);
    let result = table_contents(lua, table, depth, walk);
    walk.within.pop();
    result
}

fn table_contents(
    lua: &Lua,
    table: &mlua::Table,
    depth: usize,
    walk: &mut Walk,
) -> Result<Json, JsonError> {
    let len = table.raw_len();
    let mut pairs = Vec::new();
    for pair in table.clone().pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair.map_err(|_| JsonError::Unsupported("table".into()))?;
        pairs.push((key, value));
    }
    let is_array = !pairs.is_empty()
        && pairs.len() == len
        && pairs.iter().all(|(key, _)| match key {
            LuaValue::Integer(i) => *i >= 1 && (*i as usize) <= len,
            LuaValue::Number(n) => *n >= 1.0 && (*n as usize) <= len && *n == n.trunc(),
            _ => false,
        });
    if pairs.is_empty() || is_array {
        let mut items = Vec::with_capacity(len);
        for index in 1..=len {
            let value: LuaValue = table
                .raw_get(index)
                .map_err(|_| JsonError::Unsupported("table".into()))?;
            items.push(convert(lua, &value, depth + 1, walk)?);
        }
        return Ok(Json::Array(items));
    }
    let mut map = Map::new();
    for (key, value) in pairs {
        let key = object_key(lua, &key)?;
        walk.take(key.len() + 3)?;
        let value = convert(lua, &value, depth + 1, walk)?;
        map.insert(key, value);
    }
    Ok(Json::Object(map))
}

fn object_key(lua: &Lua, key: &LuaValue) -> Result<String, JsonError> {
    Ok(match key {
        LuaValue::String(s) => {
            let bytes = s.as_bytes();
            std::str::from_utf8(&bytes)
                .map_err(|_| JsonError::InvalidUtf8)?
                .to_owned()
        }
        LuaValue::Integer(i) => i.to_string(),
        LuaValue::Number(n) => {
            if !n.is_finite() {
                return Err(JsonError::NonFinite);
            }
            format_number(*n)
        }
        LuaValue::Boolean(b) => b.to_string(),
        other => return Err(JsonError::Unsupported(lua_type_name(lua, other))),
    })
}

/// Convert stored JSON to a fresh Lua value (deep copy on every call).
pub(super) fn json_to_lua(lua: &Lua, value: &Json) -> ApiResult<LuaValue> {
    Ok(match value {
        Json::Null => LuaValue::Nil,
        Json::Bool(b) => LuaValue::Boolean(*b),
        Json::Number(n) => match n.as_i64() {
            Some(i) => mlua::IntoLua::into_lua(i, lua)?,
            None => LuaValue::Number(n.as_f64().unwrap_or(0.0)),
        },
        Json::String(s) => LuaValue::String(lua.create_string(s)?),
        Json::Array(items) => {
            let table = lua.create_table()?;
            for (index, item) in items.iter().enumerate() {
                table.raw_set(index + 1, json_to_lua(lua, item)?)?;
            }
            LuaValue::Table(table)
        }
        Json::Object(map) => {
            let table = lua.create_table()?;
            for (key, item) in map {
                let value = json_to_lua(lua, item)?;
                if !value.is_nil() {
                    table.raw_set(key.as_str(), value)?;
                }
            }
            LuaValue::Table(table)
        }
    })
}
