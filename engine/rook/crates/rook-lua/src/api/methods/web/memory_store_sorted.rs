//! MemoryStoreSortedMap: copy-isolated items with optional numeric/string
//! sort keys, deterministic ordering, exclusive range bounds, atomic
//! version-checked UpdateAsync transforms and engine-clock expiry.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

use mlua::{Lua, MultiValue, Value as LuaValue};
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;
use serde_json::Value as Json;

use super::memory_store_value::{
    SortKey, TRANSFORM_FAILED, UPDATE_CONFLICT, checked_value, compare_items, compare_sort_keys,
    count_arg, expiration_arg, invalid, key_arg, key_from_lua, reached, sort_key_from_lua,
    sort_key_to_lua, value_to_lua,
};
use super::memory_stores::{ensure_server, now as clock_now, state};
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, lua_error_message};

const MAX_UPDATE_ATTEMPTS: usize = 6;

#[derive(Debug)]
struct SortedItem {
    value: Json,
    sort_key: Option<SortKey>,
    expires_at: f64,
}

#[derive(Debug, Default)]
pub(super) struct SortedMapStore {
    items: FxHashMap<String, SortedItem>,
    versions: FxHashMap<String, u64>,
    next_version: u64,
}

#[derive(Debug, Clone)]
struct Bound {
    key: Option<String>,
    sort_key: Option<SortKey>,
}

impl SortedMapStore {
    fn bump(&mut self, key: &str) {
        self.next_version += 1;
        self.versions.insert(key.to_owned(), self.next_version);
    }

    fn expire(&mut self, now: f64) {
        let expired: Vec<String> = self
            .items
            .iter()
            .filter(|(_, item)| reached(now, item.expires_at))
            .map(|(key, _)| key.clone())
            .collect();
        for key in expired {
            self.items.remove(&key);
            self.bump(&key);
        }
    }

    fn version(&self, key: &str) -> u64 {
        self.versions.get(key).copied().unwrap_or(0)
    }
}

fn sorted_store(lua: &Lua, this: InstanceId) -> ApiResult<Rc<RefCell<SortedMapStore>>> {
    let handle = state(lua)?;
    handle
        .0
        .borrow()
        .sorted_instances
        .get(&this)
        .cloned()
        .ok_or_else(|| ScriptError("MemoryStoreSortedMap is not available in this session.".into()))
}

fn parse_bound(a: &Args, index: usize, which: &str) -> ApiResult<Option<Bound>> {
    match a.get(index) {
        LuaValue::Nil => Ok(None),
        LuaValue::Table(table) => {
            let key_value: LuaValue = table.raw_get("key")?;
            let sort_value: LuaValue = table.raw_get("sortKey")?;
            let key = if key_value.is_nil() {
                None
            } else {
                Some(key_from_lua(&key_value)?)
            };
            let sort_key = sort_key_from_lua(&sort_value)?;
            if key.is_none() && sort_key.is_none() {
                return Err(invalid(format!("{which} must specify key or sortKey")));
            }
            Ok(Some(Bound { key, sort_key }))
        }
        _ => Err(invalid(format!(
            "{which} must be a table with key and/or sortKey"
        ))),
    }
}

fn above_lower(key: &str, sort_key: Option<&SortKey>, bound: &Bound) -> bool {
    match (&bound.key, &bound.sort_key) {
        (Some(bound_key), Some(bound_sort)) => {
            compare_items(key, sort_key, bound_key, Some(bound_sort)) == Ordering::Greater
        }
        (Some(bound_key), None) => key > bound_key.as_str(),
        (None, Some(bound_sort)) => {
            compare_sort_keys(sort_key, Some(bound_sort)) == Ordering::Greater
        }
        (None, None) => true,
    }
}

fn below_upper(key: &str, sort_key: Option<&SortKey>, bound: &Bound) -> bool {
    match (&bound.key, &bound.sort_key) {
        (Some(bound_key), Some(bound_sort)) => {
            compare_items(key, sort_key, bound_key, Some(bound_sort)) == Ordering::Less
        }
        (Some(bound_key), None) => key < bound_key.as_str(),
        (None, Some(bound_sort)) => compare_sort_keys(sort_key, Some(bound_sort)) == Ordering::Less,
        (None, None) => true,
    }
}

fn get_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let key = key_arg(a, 0)?;
    let store = sorted_store(lua, this)?;
    let now = clock_now(lua);
    let item = {
        let mut store = store.borrow_mut();
        store.expire(now);
        store
            .items
            .get(&key)
            .map(|item| (item.value.clone(), item.sort_key.clone()))
    };
    match item {
        Some((value, sort_key)) => Outcome::ret(
            lua,
            (
                value_to_lua(lua, &value)?,
                sort_key_to_lua(lua, sort_key.as_ref())?,
            ),
        ),
        None => Outcome::ret(lua, (LuaValue::Nil, LuaValue::Nil)),
    }
}

fn set_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let key = key_arg(a, 0)?;
    let value = checked_value(a.get(1))?;
    let expiration = expiration_arg(a, 2)?;
    let sort_key = sort_key_from_lua(a.get(3))?;
    let store = sorted_store(lua, this)?;
    let now = clock_now(lua);
    let existed = {
        let mut store = store.borrow_mut();
        store.expire(now);
        let existed = store.items.contains_key(&key);
        store.items.insert(
            key.clone(),
            SortedItem {
                value,
                sort_key,
                expires_at: now + expiration,
            },
        );
        store.bump(&key);
        existed
    };
    Outcome::ret(lua, existed)
}

fn remove_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let key = key_arg(a, 0)?;
    let store = sorted_store(lua, this)?;
    let now = clock_now(lua);
    let mut store = store.borrow_mut();
    store.expire(now);
    if store.items.remove(&key).is_some() {
        store.bump(&key);
    }
    drop(store);
    Outcome::ret(lua, ())
}

fn get_size_async(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let store = sorted_store(lua, this)?;
    let now = clock_now(lua);
    let mut store = store.borrow_mut();
    store.expire(now);
    let size = store.items.len();
    drop(store);
    Outcome::ret(lua, size as i64)
}

fn get_range_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let direction = a.enum_value(lua, 0, "SortDirection")?;
    let count = count_arg(a, 1, 1, 200, "count")?;
    let lower = parse_bound(a, 2, "exclusiveLowerBound")?;
    let upper = parse_bound(a, 3, "exclusiveUpperBound")?;
    let store = sorted_store(lua, this)?;
    let now = clock_now(lua);
    let mut entries: Vec<(String, Json, Option<SortKey>)> = {
        let mut store = store.borrow_mut();
        store.expire(now);
        let mut entries: Vec<(String, Json, Option<SortKey>)> = store
            .items
            .iter()
            .map(|(key, item)| (key.clone(), item.value.clone(), item.sort_key.clone()))
            .collect();
        entries.sort_by(|a, b| compare_items(&a.0, a.2.as_ref(), &b.0, b.2.as_ref()));
        entries
    };
    if let Some(lower) = &lower {
        entries.retain(|(key, _, sort_key)| above_lower(key, sort_key.as_ref(), lower));
    }
    if let Some(upper) = &upper {
        entries.retain(|(key, _, sort_key)| below_upper(key, sort_key.as_ref(), upper));
    }
    if direction == 1 {
        entries.reverse();
    }
    entries.truncate(count);
    let list = lua.create_table()?;
    for (index, (key, value, sort_key)) in entries.iter().enumerate() {
        let item = lua.create_table()?;
        item.set("key", key.as_str())?;
        item.set("value", value_to_lua(lua, value)?)?;
        if sort_key.is_some() {
            item.set("sortKey", sort_key_to_lua(lua, sort_key.as_ref())?)?;
        }
        list.raw_set(index + 1, item)?;
    }
    Outcome::ret(lua, list)
}

fn update_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let key = key_arg(a, 0)?;
    let transform = a.function(1)?;
    let expiration = expiration_arg(a, 2)?;
    let store = sorted_store(lua, this)?;
    for attempt in 1..=MAX_UPDATE_ATTEMPTS {
        let now = clock_now(lua);
        let (version, old) = {
            let mut store = store.borrow_mut();
            store.expire(now);
            (
                store.version(&key),
                store
                    .items
                    .get(&key)
                    .map(|item| (item.value.clone(), item.sort_key.clone())),
            )
        };
        let (old_value, old_sort) = match old {
            Some((value, sort_key)) => (
                value_to_lua(lua, &value)?,
                sort_key_to_lua(lua, sort_key.as_ref())?,
            ),
            None => (LuaValue::Nil, LuaValue::Nil),
        };
        let returned = transform
            .call::<MultiValue>((old_value, old_sort))
            .map_err(|error| {
                ScriptError(format!(
                    "{TRANSFORM_FAILED} ({})",
                    lua_error_message(&error)
                ))
            })?;
        let returned = returned.into_vec();
        let new_value_lua = returned.first().cloned().unwrap_or(LuaValue::Nil);
        if new_value_lua.is_nil() {
            return Outcome::ret(lua, (LuaValue::Nil, LuaValue::Nil));
        }
        let new_value = checked_value(&new_value_lua)?;
        let new_sort_lua = returned.get(1).cloned().unwrap_or(LuaValue::Nil);
        let new_sort = sort_key_from_lua(&new_sort_lua)?;
        let now = clock_now(lua);
        let applied = {
            let mut store = store.borrow_mut();
            store.expire(now);
            if store.version(&key) == version {
                store.items.insert(
                    key.clone(),
                    SortedItem {
                        value: new_value.clone(),
                        sort_key: new_sort.clone(),
                        expires_at: now + expiration,
                    },
                );
                store.bump(&key);
                true
            } else {
                false
            }
        };
        if applied {
            return Outcome::ret(
                lua,
                (
                    value_to_lua(lua, &new_value)?,
                    sort_key_to_lua(lua, new_sort.as_ref())?,
                ),
            );
        }
        if attempt == MAX_UPDATE_ATTEMPTS {
            break;
        }
    }
    Err(ScriptError(UPDATE_CONFLICT.into()))
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("MemoryStoreSortedMap", "GetAsync") => get_async,
        ("MemoryStoreSortedMap", "GetRangeAsync") => get_range_async,
        ("MemoryStoreSortedMap", "GetSizeAsync") => get_size_async,
        ("MemoryStoreSortedMap", "RemoveAsync") => remove_async,
        ("MemoryStoreSortedMap", "SetAsync") => set_async,
        ("MemoryStoreSortedMap", "UpdateAsync") => update_async,
        _ => return None,
    })
}
