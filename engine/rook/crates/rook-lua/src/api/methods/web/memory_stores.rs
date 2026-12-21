//! Offline MemoryStoreService simulation for a single server DataModel.
//!
//! State lives in this Lua state's registry so each experience/session is
//! isolated, never touches Roblox's live services, and expires against the
//! deterministic DataModel scheduler clock. Client DataModels are refused.
//! Values are stored as owned JSON-compatible data so every read and write
//! is a deep copy with no Lua table aliasing.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{AnyUserData, Lua, UserData};
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use super::RawMethod;
use super::memory_store_hash::HashMapStore;
use super::memory_store_queue::{QueueStore, ReadWaiter};
use super::memory_store_sorted::SortedMapStore;
use super::memory_store_value::{
    CLIENT_DENIED, expiration_arg, int64_arg, invalid, reached, store_name_arg,
};
use crate::api::instance::push_instance;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

#[derive(Debug, Clone)]
pub(super) struct QueueInstance {
    pub(super) store: Rc<RefCell<QueueStore>>,
    pub(super) invisibility_timeout: f64,
}

#[derive(Debug, Default)]
pub(super) struct CounterStore {
    value: i64,
    expires_at: Option<f64>,
}

impl CounterStore {
    fn expire(&mut self, now: f64) {
        if self.expires_at.is_some_and(|at| reached(now, at)) {
            self.value = 0;
            self.expires_at = None;
        }
    }

    fn get(&mut self, now: f64) -> i64 {
        self.expire(now);
        self.value
    }

    fn increment(&mut self, now: f64, delta: i64, expiration: f64) -> Result<i64, ScriptError> {
        self.expire(now);
        let Some(value) = self.value.checked_add(delta) else {
            return Err(ScriptError("InvalidRequest: Increment overflow.".into()));
        };
        self.value = value;
        self.expires_at = Some(now + expiration);
        Ok(value)
    }
}

#[derive(Debug, Default)]
pub(super) struct MemoryStores {
    pub(super) counters: FxHashMap<String, Rc<RefCell<CounterStore>>>,
    pub(super) counter_instances: FxHashMap<InstanceId, Rc<RefCell<CounterStore>>>,
    pub(super) counter_cache: FxHashMap<String, InstanceId>,
    pub(super) hashes: FxHashMap<String, Rc<RefCell<HashMapStore>>>,
    pub(super) hash_instances: FxHashMap<InstanceId, Rc<RefCell<HashMapStore>>>,
    pub(super) hash_cache: FxHashMap<String, InstanceId>,
    pub(super) queues: FxHashMap<String, Rc<RefCell<QueueStore>>>,
    pub(super) queue_instances: FxHashMap<InstanceId, QueueInstance>,
    pub(super) queue_cache: FxHashMap<String, InstanceId>,
    pub(super) sorted_maps: FxHashMap<String, Rc<RefCell<SortedMapStore>>>,
    pub(super) sorted_instances: FxHashMap<InstanceId, Rc<RefCell<SortedMapStore>>>,
    pub(super) sorted_cache: FxHashMap<String, InstanceId>,
    pub(super) waiters: FxHashMap<u64, ReadWaiter>,
    pub(super) next_waiter: u64,
    pub(super) next_read_id: u64,
}

#[derive(Debug, Clone)]
pub(super) struct StateHandle(pub(super) Rc<RefCell<MemoryStores>>);

impl UserData for StateHandle {}

pub(super) fn state(lua: &Lua) -> ApiResult<StateHandle> {
    if let Some(ud) = lua.named_registry_value::<Option<AnyUserData>>("rook.memory_stores")?
        && let Ok(handle) = ud.borrow::<StateHandle>()
    {
        return Ok(handle.clone());
    }
    let handle = StateHandle(Rc::new(RefCell::new(MemoryStores::default())));
    let ud = lua.create_userdata(handle.clone())?;
    lua.set_named_registry_value("rook.memory_stores", ud)?;
    Ok(handle)
}

pub(super) fn ensure_server(lua: &Lua) -> ApiResult<()> {
    if with_world(lua, |world| world.is_client) {
        Err(ScriptError(CLIENT_DENIED.into()))
    } else {
        Ok(())
    }
}

pub(super) fn now(lua: &Lua) -> f64 {
    with_world(lua, |world| world.scheduler.now())
}

pub(super) fn create_instance(lua: &Lua, class: &str, name: &str) -> ApiResult<InstanceId> {
    with_world(lua, |world| -> Result<InstanceId, rook_dom::DomError> {
        let id = world.dom.create_by_name(class)?;
        world.dom.set_name(id, name.to_owned())?;
        Ok(id)
    })
    .map_err(ScriptError::from)
}

fn alive(lua: &Lua, id: InstanceId) -> bool {
    with_world(lua, |world| world.dom.get(id).is_some())
}

fn get_distributed_counter(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let name = store_name_arg(a, 0)?;
    let handle = state(lua)?;
    let cache_key = format!("counter\0{name}");
    if let Some(id) = handle.0.borrow().counter_cache.get(&cache_key).copied()
        && alive(lua, id)
    {
        return Outcome::ret(lua, push_instance(lua, id)?);
    }
    let id = create_instance(lua, "MemoryStoreDistributedCounter", &name)?;
    {
        let mut state = handle.0.borrow_mut();
        let store = state
            .counters
            .entry(name)
            .or_insert_with(|| Rc::new(RefCell::new(CounterStore::default())))
            .clone();
        state.counter_instances.insert(id, store);
        state.counter_cache.insert(cache_key, id);
    }
    Outcome::ret(lua, push_instance(lua, id)?)
}

fn counter_store(lua: &Lua, this: InstanceId) -> ApiResult<Rc<RefCell<CounterStore>>> {
    let handle = state(lua)?;
    handle
        .0
        .borrow()
        .counter_instances
        .get(&this)
        .cloned()
        .ok_or_else(|| {
            ScriptError("MemoryStoreDistributedCounter is not available in this session.".into())
        })
}

fn counter_get_async(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let store = counter_store(lua, this)?;
    let now = now(lua);
    let value = store.borrow_mut().get(now);
    Outcome::ret(lua, value)
}

fn counter_increment_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let delta = int64_arg(a, 0)?;
    let expiration = expiration_arg(a, 1)?;
    let store = counter_store(lua, this)?;
    let now = now(lua);
    let value = store.borrow_mut().increment(now, delta, expiration)?;
    Outcome::ret(lua, value)
}

fn get_hash_map(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let name = store_name_arg(a, 0)?;
    let handle = state(lua)?;
    let cache_key = format!("hash\0{name}");
    if let Some(id) = handle.0.borrow().hash_cache.get(&cache_key).copied()
        && alive(lua, id)
    {
        return Outcome::ret(lua, push_instance(lua, id)?);
    }
    let id = create_instance(lua, "MemoryStoreHashMap", &name)?;
    {
        let mut state = handle.0.borrow_mut();
        let store = state
            .hashes
            .entry(name)
            .or_insert_with(|| Rc::new(RefCell::new(HashMapStore::default())))
            .clone();
        state.hash_instances.insert(id, store);
        state.hash_cache.insert(cache_key, id);
    }
    Outcome::ret(lua, push_instance(lua, id)?)
}

fn get_queue(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let name = store_name_arg(a, 0)?;
    let timeout = super::memory_store_value::opt_int_arg(a, 1, 30)?;
    if timeout < 0 {
        return Err(invalid("invisibilityTimeout must be non-negative"));
    }
    let handle = state(lua)?;
    let cache_key = format!("queue\0{name}\0{timeout}");
    if let Some(id) = handle.0.borrow().queue_cache.get(&cache_key).copied()
        && alive(lua, id)
    {
        return Outcome::ret(lua, push_instance(lua, id)?);
    }
    let id = create_instance(lua, "MemoryStoreQueue", &name)?;
    {
        let mut state = handle.0.borrow_mut();
        let store = state
            .queues
            .entry(name)
            .or_insert_with(|| Rc::new(RefCell::new(QueueStore::default())))
            .clone();
        state.queue_instances.insert(
            id,
            QueueInstance {
                store,
                invisibility_timeout: timeout as f64,
            },
        );
        state.queue_cache.insert(cache_key, id);
    }
    Outcome::ret(lua, push_instance(lua, id)?)
}

fn get_sorted_map(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let name = store_name_arg(a, 0)?;
    let handle = state(lua)?;
    let cache_key = format!("sorted\0{name}");
    if let Some(id) = handle.0.borrow().sorted_cache.get(&cache_key).copied()
        && alive(lua, id)
    {
        return Outcome::ret(lua, push_instance(lua, id)?);
    }
    let id = create_instance(lua, "MemoryStoreSortedMap", &name)?;
    {
        let mut state = handle.0.borrow_mut();
        let store = state
            .sorted_maps
            .entry(name)
            .or_insert_with(|| Rc::new(RefCell::new(SortedMapStore::default())))
            .clone();
        state.sorted_instances.insert(id, store);
        state.sorted_cache.insert(cache_key, id);
    }
    Outcome::ret(lua, push_instance(lua, id)?)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if let Some(method) = super::memory_store_hash::native(owner, name) {
        return Some(method);
    }
    if let Some(method) = super::memory_store_queue::native(owner, name) {
        return Some(method);
    }
    if let Some(method) = super::memory_store_sorted::native(owner, name) {
        return Some(method);
    }
    Some(match (owner, name) {
        ("MemoryStoreDistributedCounter", "GetAsync") => counter_get_async,
        ("MemoryStoreDistributedCounter", "IncrementAsync") => counter_increment_async,
        ("MemoryStoreService", "GetDistributedCounter") => get_distributed_counter,
        ("MemoryStoreService", "GetHashMap") => get_hash_map,
        ("MemoryStoreService", "GetQueue") => get_queue,
        ("MemoryStoreService", "GetSortedMap") => get_sorted_map,
        _ => return None,
    })
}
