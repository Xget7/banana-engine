//! MemoryStoreHashMap: copy-isolated key/value items with engine-clock
//! expiry, atomic version-checked UpdateAsync transforms and paginated
//! snapshots (ListItemsAsync -> MemoryStoreHashMapPages).

use super::ensure_server;
use super::memory_store_value::CLIENT_DENIED;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use serde_json::Value as Json;

use super::memory_store_value::{
    EXPIRATION_INVALID, checked_value, count_arg, count_outside, expiration_arg, int64_arg,
    key_arg, transforming, value_to_lua,
};
use super::memory_stores::{now as clock_now, state};
use super::pages;
use super::versioned::{Expires, Versioned};
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn};

#[derive(Debug)]
pub(super) struct MapItem {
    value: Json,
    expires_at: f64,
}

pub(super) type HashMapStore = Versioned<MapItem>;

impl Expires for MapItem {
    fn expires_at(&self) -> f64 {
        self.expires_at
    }
}

impl Versioned<MapItem> {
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
    ensure_server(lua, CLIENT_DENIED)?;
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
        None => Outcome::ret(lua, ()),
    }
}

fn set_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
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
    ensure_server(lua, CLIENT_DENIED)?;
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
    ensure_server(lua, CLIENT_DENIED)?;
    let key = key_arg(a, 0)?;
    let transform = a.function(1)?;
    let expiration = expiration_arg(a, 2)?;
    let store = hash_store(lua, this)?;
    let seen = Rc::new(Cell::new(0));
    let read = {
        let (store, key, seen) = (store.clone(), key.clone(), seen.clone());
        api_fn(lua, move |lua, _| {
            let (version, old) = store.borrow_mut().snapshot(clock_now(lua), &key);
            seen.set(version);
            match old {
                Some(value) => Outcome::ret(lua, value_to_lua(lua, &value)?),
                None => Outcome::ret(lua, LuaValue::Nil),
            }
        })?
    };
    let write = api_fn(lua, move |lua, returned| {
        let first = returned.into_iter().next().unwrap_or(LuaValue::Nil);
        if first.is_nil() {
            return Outcome::ret(lua, true);
        }
        let value = checked_value(&first)?;
        let now = clock_now(lua);
        {
            let mut store = store.borrow_mut();
            store.expire(now);
            if store.version(&key) != seen.get() {
                return Outcome::ret(lua, false);
            }
            store.items.insert(
                key.clone(),
                MapItem {
                    value: value.clone(),
                    expires_at: now + expiration,
                },
            );
            store.bump(&key);
        }
        Outcome::ret(lua, (true, value_to_lua(lua, &value)?))
    })?;
    transforming(lua, transform, read, write)
}

fn list_items_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    if int64_arg(a, 0)? < 1 {
        return Err(ScriptError(EXPIRATION_INVALID.into()));
    }
    let count = count_arg(a, 0, 200, &count_outside(200))?;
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
