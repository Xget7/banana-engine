//! MemoryStoreQueue: priority/FIFO items with deterministic engine-clock
//! expiry, invisibility windows that reveal unremoved items again, and a
//! waitTimeout that yields the caller and polls every two seconds on the
//! DataModel scheduler without touching any network.

use super::ensure_server;
use super::memory_store_value::CLIENT_DENIED;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

use mlua::prelude::LuaThreadStatus as ThreadStatus;
use mlua::{Function, Lua, MultiValue, Thread, Value as LuaValue};
use rook_dom::InstanceId;
use serde_json::Value as Json;

use super::memory_store_value::{
    checked_value, count_arg, count_outside, expiration_arg, finite_number_arg, reached,
    value_to_lua, wait_timeout_arg,
};
use super::memory_stores::{QueueInstance, now as clock_now, state};
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, with_world};
use crate::runtime::scheduler::Queue;
use crate::runtime::threads;
use crate::runtime::world::Job;

const READ_POLL_SECONDS: f64 = 2.0;

#[derive(Debug)]
struct Invisible {
    read_id: String,
    until: f64,
}

#[derive(Debug)]
struct QueueItem {
    seq: u64,
    value: Json,
    priority: f64,
    expires_at: f64,
    invisible: Option<Invisible>,
}

#[derive(Debug, Default)]
pub(super) struct QueueStore {
    items: Vec<QueueItem>,
    next_seq: u64,
}

impl QueueStore {
    fn cleanup(&mut self, now: f64) {
        self.items.retain(|item| !reached(now, item.expires_at));
        for item in &mut self.items {
            if item
                .invisible
                .as_ref()
                .is_some_and(|invisible| reached(now, invisible.until))
            {
                item.invisible = None;
            }
        }
    }

    fn add(&mut self, now: f64, value: Json, expiration: f64, priority: f64) {
        self.cleanup(now);
        self.next_seq += 1;
        self.items.push(QueueItem {
            seq: self.next_seq,
            value,
            priority,
            expires_at: now + expiration,
            invisible: None,
        });
    }

    fn size(&mut self, now: f64, exclude_invisible: bool) -> usize {
        self.cleanup(now);
        if exclude_invisible {
            self.items
                .iter()
                .filter(|item| item.invisible.is_none())
                .count()
        } else {
            self.items.len()
        }
    }

    fn read(
        &mut self,
        now: f64,
        count: usize,
        all_or_nothing: bool,
        invisibility_timeout: f64,
        read_id: &str,
    ) -> Option<Vec<Json>> {
        self.cleanup(now);
        let mut candidates: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.invisible.is_none())
            .map(|(index, _)| index)
            .collect();
        candidates.sort_by(|&a, &b| {
            let left = &self.items[a];
            let right = &self.items[b];
            right
                .priority
                .partial_cmp(&left.priority)
                .unwrap_or(Ordering::Equal)
                .then_with(|| left.seq.cmp(&right.seq))
        });
        let available = candidates.len();
        if available == 0 || (all_or_nothing && available < count) {
            return None;
        }
        let take = available.min(count);
        let mut values = Vec::with_capacity(take);
        let until = now + invisibility_timeout;
        for index in candidates.into_iter().take(take) {
            let item = &mut self.items[index];
            item.invisible = Some(Invisible {
                read_id: read_id.to_owned(),
                until,
            });
            values.push(item.value.clone());
        }
        Some(values)
    }

    fn remove(&mut self, now: f64, read_id: &str) {
        self.cleanup(now);
        self.items.retain(|item| {
            !item
                .invisible
                .as_ref()
                .is_some_and(|invisible| invisible.read_id == read_id)
        });
    }
}

#[derive(Debug)]
pub(super) struct ReadWaiter {
    pub(super) thread: Thread,
    pub(super) store: Rc<RefCell<QueueStore>>,
    pub(super) count: usize,
    pub(super) all_or_nothing: bool,
    pub(super) invisibility_timeout: f64,
    pub(super) deadline: Option<f64>,
}

fn queue_instance(lua: &Lua, this: InstanceId) -> ApiResult<QueueInstance> {
    let handle = state(lua)?;
    handle
        .0
        .borrow()
        .queue_instances
        .get(&this)
        .cloned()
        .ok_or_else(|| ScriptError("MemoryStoreQueue is not available in this session.".into()))
}

fn next_read_id(lua: &Lua) -> ApiResult<String> {
    let handle = state(lua)?;
    let mut state = handle.0.borrow_mut();
    state.next_read_id += 1;
    let hash = blake3::hash(&state.next_read_id.to_le_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&hash.as_bytes()[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn read_result(lua: &Lua, values: &[Json], id: String) -> ApiResult<(mlua::Table, String)> {
    let items = lua.create_table()?;
    for (index, value) in values.iter().enumerate() {
        items.raw_set(index + 1, value_to_lua(lua, value)?)?;
    }
    Ok((items, id))
}

fn add_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let value = checked_value(a.get(0))?;
    let expiration = expiration_arg(a, 1)?;
    let priority = finite_number_arg(a, 2, 0.0)?;
    let instance = queue_instance(lua, this)?;
    let now = clock_now(lua);
    instance
        .store
        .borrow_mut()
        .add(now, value, expiration, priority);
    Outcome::ret(lua, ())
}

fn get_size_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let exclude_invisible = a.bool_or(0, false)?;
    let instance = queue_instance(lua, this)?;
    let now = clock_now(lua);
    let size = instance.store.borrow_mut().size(now, exclude_invisible);
    Outcome::ret(lua, size as i64)
}

fn next_delay(now: f64, deadline: Option<f64>) -> f64 {
    let mut delay = READ_POLL_SECONDS;
    if let Some(deadline) = deadline {
        let remaining = deadline - now;
        if remaining < delay {
            delay = remaining;
        }
    }
    delay
}

fn retry_function(lua: &Lua) -> ApiResult<Function> {
    if let Some(function) =
        lua.named_registry_value::<Option<Function>>("rook.memory_read_retry")?
    {
        return Ok(function);
    }
    let function = api_fn(lua, retry_read)?;
    lua.set_named_registry_value("rook.memory_read_retry", function.clone())?;
    Ok(function)
}

fn schedule_retry(lua: &Lua, token: u64, delay: f64) -> ApiResult<()> {
    let function = retry_function(lua)?;
    let job = Job::Call {
        func: function,
        args: vec![LuaValue::Number(token as f64)],
        legacy_since: None,
    };
    with_world(lua, |world| {
        world.scheduler.schedule(Queue::Task, delay, job);
    });
    Ok(())
}

fn read_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let count = count_arg(a, 0, 100, &count_outside(100))?;
    let all_or_nothing = a.bool_or(1, false)?;
    let wait_timeout = wait_timeout_arg(a, 2)?;
    let instance = queue_instance(lua, this)?;
    let now = clock_now(lua);
    let read_id = next_read_id(lua)?;
    let read = instance.store.borrow_mut().read(
        now,
        count,
        all_or_nothing,
        instance.invisibility_timeout,
        &read_id,
    );
    if let Some(values) = read {
        return Outcome::ret(lua, read_result(lua, &values, read_id)?);
    }
    if wait_timeout == 0.0 {
        return Outcome::ret(lua, ());
    }
    let deadline = (wait_timeout >= 0.0).then_some(now + wait_timeout);
    let delay = next_delay(now, deadline);
    if delay <= 0.0 {
        return Outcome::ret(lua, ());
    }
    let token = {
        let handle = state(lua)?;
        let mut state = handle.0.borrow_mut();
        state.next_waiter += 1;
        let token = state.next_waiter;
        state.waiters.insert(
            token,
            ReadWaiter {
                thread: lua.current_thread(),
                store: instance.store,
                count,
                all_or_nothing,
                invisibility_timeout: instance.invisibility_timeout,
                deadline,
            },
        );
        token
    };
    schedule_retry(lua, token, delay)?;
    Ok(Outcome::Yield)
}

fn retry_read(lua: &Lua, arguments: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(arguments, "ReadAsync");
    let token = a.number(0)? as u64;
    let waiter = {
        let handle = state(lua)?;
        handle.0.borrow_mut().waiters.remove(&token)
    };
    let Some(waiter) = waiter else {
        return Outcome::ret(lua, ());
    };
    if waiter.thread.status() != ThreadStatus::Resumable {
        return Outcome::ret(lua, ());
    }
    let now = clock_now(lua);
    let read_id = next_read_id(lua)?;
    let read = waiter.store.borrow_mut().read(
        now,
        waiter.count,
        waiter.all_or_nothing,
        waiter.invisibility_timeout,
        &read_id,
    );
    if let Some(values) = read {
        let result = read_result(lua, &values, read_id)?;
        threads::resume(lua, &waiter.thread, result);
        return Outcome::ret(lua, ());
    }
    let expired = waiter
        .deadline
        .is_some_and(|deadline| reached(now, deadline));
    let delay = next_delay(now, waiter.deadline);
    if expired || delay <= 0.0 {
        threads::resume(lua, &waiter.thread, ());
        return Outcome::ret(lua, ());
    }
    {
        let handle = state(lua)?;
        handle.0.borrow_mut().waiters.insert(token, waiter);
    }
    schedule_retry(lua, token, delay)?;
    Outcome::ret(lua, ())
}

fn remove_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let read_id = a.string(0)?;
    let instance = queue_instance(lua, this)?;
    let now = clock_now(lua);
    instance.store.borrow_mut().remove(now, &read_id);
    Outcome::ret(lua, ())
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("MemoryStoreQueue", "AddAsync") => add_async,
        ("MemoryStoreQueue", "GetSizeAsync") => get_size_async,
        ("MemoryStoreQueue", "ReadAsync") => read_async,
        ("MemoryStoreQueue", "RemoveAsync") => remove_async,
        _ => return None,
    })
}
