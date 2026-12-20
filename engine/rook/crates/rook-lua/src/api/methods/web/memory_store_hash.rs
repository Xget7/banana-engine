//! MemoryStoreHashMap: copy-isolated key/value items with engine-clock
//! expiry, atomic version-checked UpdateAsync transforms and paginated
//! snapshots (ListItemsAsync -> MemoryStoreHashMapPages).

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, MultiValue, Value as LuaValue};
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;
use serde_json::Value as Json;

use super::memory_store_value::{
    TRANSFORM_FAILED, UPDATE_CONFLICT, checked_value, count_arg, expiration_arg, key_arg, reached,
    value_to_lua,
};
use super::memory_stores::{ensure_server, now as clock_now, state};
use super::pages;
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, lua_error_message};

/// Roblox retries conflicting update callbacks after re-reading; the exact
/// server cap is not documented, so this local bound keeps a forever-mutating
/// callback from spinning forever (Approximation).
const MAX_UPDATE_ATTEMPTS: usize = 6;

#[derive(Debug)]
struct MapItem {
    value: Json,
    expires_at: f64,
}

#[derive(Debug, Default)]
pub(super) struct HashMapStore {
    items: FxHashMap<String, MapItem>,
    versions: FxHashMap<String, u64>,
    next_version: u64,
}

impl HashMapStore {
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

    fn snapshot(&mut self, now: f64, key: &str) -> (u64, Option<Json>) {
        self.expire(now);
        (
            self.version(key),
            self.items.get(key).map(|item| item.value.clone()),
        )
    }
}

fn hash_store(lua: &Lua, this: InstanceId) -> ApiResult<Rc<RefCell<HashMapStore>>> {
    let handle = state(lua)?;
    handle
        .0
        .borrow()
        .hash_instances
        .get(&this)
        .cloned()
        .ok_or_else(|| ScriptError("MemoryStoreHashMap is not available in this session.".into()))
}

fn get_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let key = key_arg(a, 0)?;
    let store = hash_store(lua, this)?;
    let now = clock_now(lua);
    let value = {
        let mut store = store.borrow_mut();
        store.expire(now);
        store.items.get(&key).map(|item| item.value.clone())
    };
    match value {
        Some(value) => Outcome::ret(lua, value_to_lua(lua, &value)?),
        None => Outcome::ret(lua, LuaValue::Nil),
    }
}

fn set_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let key = key_arg(a, 0)?;
    let value = checked_value(a.get(1))?;
    let expiration = expiration_arg(a, 2)?;
    let store = hash_store(lua, this)?;
    let now = clock_now(lua);
    let existed = {
        let mut store = store.borrow_mut();
        store.expire(now);
        let existed = store.items.contains_key(&key);
        store.items.insert(
            key.clone(),
            MapItem {
                value,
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
    let store = hash_store(lua, this)?;
    let now = clock_now(lua);
    let mut store = store.borrow_mut();
    store.expire(now);
    if store.items.remove(&key).is_some() {
        store.bump(&key);
    }
    drop(store);
    Outcome::ret(lua, ())
}

fn update_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let key = key_arg(a, 0)?;
    let transform = a.function(1)?;
    let expiration = expiration_arg(a, 2)?;
    let store = hash_store(lua, this)?;
    for attempt in 1..=MAX_UPDATE_ATTEMPTS {
        let now = clock_now(lua);
        let (version, old) = store.borrow_mut().snapshot(now, &key);
        let old_lua = match old {
            Some(value) => value_to_lua(lua, &value)?,
            None => LuaValue::Nil,
        };
        let returned = transform.call::<MultiValue>(old_lua).map_err(|error| {
            ScriptError(format!(
                "{TRANSFORM_FAILED} ({})",
                lua_error_message(&error)
            ))
        })?;
        let first = returned.into_iter().next().unwrap_or(LuaValue::Nil);
        if first.is_nil() {
            return Outcome::ret(lua, LuaValue::Nil);
        }
        let new_value = checked_value(&first)?;
        let now = clock_now(lua);
        let applied = {
            let mut store = store.borrow_mut();
            store.expire(now);
            if store.version(&key) == version {
                store.items.insert(
                    key.clone(),
                    MapItem {
                        value: new_value.clone(),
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
            return Outcome::ret(lua, value_to_lua(lua, &new_value)?);
        }
        if attempt == MAX_UPDATE_ATTEMPTS {
            break;
        }
    }
    Err(ScriptError(UPDATE_CONFLICT.into()))
}

fn list_items_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let count = count_arg(a, 0, 1, 200, "count")?;
    let store = hash_store(lua, this)?;
    let now = clock_now(lua);
    let mut entries: Vec<(String, Json)> = {
        let mut store = store.borrow_mut();
        store.expire(now);
        store
            .items
            .iter()
            .map(|(key, item)| (key.clone(), item.value.clone()))
            .collect()
    };
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let listing = pages::create(lua, "MemoryStoreHashMapPages", entries, count)?;
    Outcome::ret(lua, listing)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("MemoryStoreHashMap", "GetAsync") => get_async,
        ("MemoryStoreHashMap", "ListItemsAsync") => list_items_async,
        ("MemoryStoreHashMap", "RemoveAsync") => remove_async,
        ("MemoryStoreHashMap", "SetAsync") => set_async,
        ("MemoryStoreHashMap", "UpdateAsync") => update_async,
        _ => return None,
    })
}
