//! Running Luau threads: spawning and resuming them, skipping a stopped
//! script's, and the parts that build on that: reporting errors the way
//! Roblox's output does, running scheduled jobs, and firing signals.

mod errors;
mod firing;
mod jobs;
pub mod raised;
pub(crate) mod watchdog;

use crate::runtime::signal::{FireArgs, Firing, SignalKey};
use mlua::prelude::LuaThreadStatus as ThreadStatus;
use mlua::{Function, IntoLuaMulti, Lua, MultiValue, Table, Thread, Value as LuaValue};
use rook_dom::{Change, InstanceId};

use crate::api::instance::push_instance;
use crate::runtime::ctx::{ApiResult, lua_error_message, with_world};
use crate::runtime::world::{Handler, Job, MessageType, SignalBehavior, WaitKind};

pub use errors::report_error;
pub(crate) use errors::warn_traced;
pub use firing::fire_firing;
pub use firing::{
    dispatch, dispatch_range, dispatch_unrecorded, fire, fire_change, fire_with,
    write_then_take_back,
};
#[allow(unused_imports, reason = "only profiling builds name their zones")]
pub use jobs::job_label;
pub use jobs::{drain_deferred, run_job};

/// Call `func` on a new thread right away. Errors go to the output.
/// Functions of a stopped script don't run.
pub fn spawn(lua: &Lua, func: Function, args: impl IntoLuaMulti) -> mlua::Result<Thread> {
    let stopped = stopped_function(lua, &func);
    let thread = lua.create_thread(func)?;
    if !stopped {
        resume(lua, &thread, args);
    }
    Ok(thread)
}

/// Resume a suspended thread. Threads that already finished or are
/// running are skipped, and so are a stopped script's.
pub fn resume(lua: &Lua, thread: &Thread, args: impl IntoLuaMulti) {
    if thread.status() != ThreadStatus::Resumable {
        return;
    }
    if stopped_thread(lua, thread) {
        return;
    }
    let outliving = of_stopped_script(lua, thread);
    let (stops, outer) = with_world(lua, |w| {
        let outer = std::mem::replace(&mut w.turn_outlives, outliving);
        (w.scripts_stopped, outer)
    });
    let ended = match watchdog::turn(|| thread.resume::<MultiValue>(args)) {
        Ok(values) => ("finished", values),
        Err(e) => {
            report_error(lua, thread, &e);
            let message = lua
                .create_string(lua_error_message(&e))
                .map(LuaValue::String)
                .unwrap_or(LuaValue::Nil);
            ("error", MultiValue::from_iter([message]))
        }
    };
    let stopped = with_world(lua, |w| {
        let stopped = w.scripts_stopped != stops;
        w.turn_outlives = outer || stopped;
        stopped
    });
    raised::forget(lua);
    if thread.status() != ThreadStatus::Resumable {
        finalize(lua, thread, ended.0, ended.1);
    } else if stopped {
        outlive(lua, thread);
    }
}

pub(crate) fn waits(lua: &Lua) {
    if with_world(lua, |w| w.turn_outlives) {
        outlive(lua, &lua.current_thread());
    }
}

fn outlive(lua: &Lua, thread: &Thread) {
    if of_stopped_script(lua, thread)
        && let Ok(outliving) = lua.named_registry_value::<Table>("rook.outliving_threads")
    {
        let _ = outliving.raw_set(thread.clone(), true);
    }
}

fn outliving_thread(lua: &Lua, func: Function) -> mlua::Result<Thread> {
    let owner = func.environment();
    let thread = lua.create_thread(func)?;
    lua.named_registry_value::<Table>("rook.thread_owners")?
        .raw_set(thread.clone(), owner)?;
    outlive(lua, &thread);
    Ok(thread)
}

pub(crate) fn handler_for(lua: &Lua, func: Function) -> Handler {
    if set_by_outliving(lua, &func) {
        Handler::Outliving(func)
    } else {
        Handler::Call(func)
    }
}

pub(crate) fn set_by_outliving(lua: &Lua, func: &Function) -> bool {
    stopped_function(lua, func) && of_stopped_script(lua, &lua.current_thread())
}

pub(crate) fn run_registered(lua: &Lua, func: Function, outlives: bool, args: MultiValue) {
    let handler = if outlives {
        Handler::Outliving(func)
    } else {
        Handler::Call(func)
    };
    run_handler(lua, handler, args.into_vec());
}

pub(crate) fn continue_as(lua: &Lua, func: &Function, outlives: bool) -> mlua::Result<()> {
    let thread = lua.current_thread();
    lua.named_registry_value::<Table>("rook.thread_owners")?
        .raw_set(thread.clone(), func.environment())?;
    if outlives {
        outlive(lua, &thread);
    }
    Ok(())
}

fn finalize(lua: &Lua, thread: &Thread, state: &str, mut values: MultiValue) {
    let registered = lua
        .named_registry_value::<Table>("rook.finalizers")
        .and_then(|t| t.raw_get::<Option<Table>>(thread.clone()));
    if !matches!(registered, Ok(Some(_))) {
        return;
    }
    let Ok(run) = lua.named_registry_value::<Function>("rook.finalize") else {
        return;
    };
    let Ok(state) = lua.create_string(state) else {
        return;
    };
    values.push_front(LuaValue::String(state));
    values.push_front(LuaValue::Thread(thread.clone()));
    if let Err(e) = spawn(lua, run, values) {
        tracing::warn!("coroutine finalizers: {e}");
    }
}

pub fn cancel(lua: &Lua, thread: &Thread) -> ApiResult<()> {
    let close: Function = lua
        .named_registry_value::<Table>("rook.std")?
        .get("close")?;
    // Close before dropping the scheduled job: a thread that can't be
    // closed stays scheduled, and its error reaches the caller.
    let (closed, message): (bool, Option<LuaValue>) = close.call(thread.clone())?;
    if !closed {
        let message = match message {
            Some(LuaValue::String(s)) => s.to_string_lossy(),
            Some(other) => crate::runtime::ctx::args::display_value(lua, &other),
            None => "Cannot cancel thread".to_owned(),
        };
        return Err(message.into());
    }
    finalize(lua, thread, "cancelled", MultiValue::new());
    with_world(lua, |w| {
        w.scheduler
            .cancel(|j| matches!(j, Job::Resume { thread: t, .. } if t == thread));
    });
    clear_epoch(lua, thread);
    Ok(())
}

/// Whether `func` belongs to a stopped script.
pub(crate) fn stopped_function(lua: &Lua, func: &Function) -> bool {
    with_world(lua, |w| w.scripts_stopped > 0)
        && func
            .environment()
            .is_some_and(|env| crate::api::scripts::is_stopped_env(lua, env))
}

/// A new thread that will call `func` for the running thread's script,
/// whoever made `func`: it stops with that script (measured: a function of
/// another script that a stopped one deferred never runs; engine test
/// `scripts_start_inside_the_change_that_makes_them_runnable`).
pub(crate) fn thread_for(lua: &Lua, func: Function) -> mlua::Result<Thread> {
    let owners = lua.named_registry_value::<Table>("rook.thread_owners")?;
    let owner = match owners.raw_get::<Option<Table>>(lua.current_thread())? {
        Some(owner) => Some(owner),
        None => running_script_env(lua).or_else(|| func.environment()),
    };
    let thread = lua.create_thread(func)?;
    owners.raw_set(thread.clone(), owner)?;
    if with_world(lua, |w| w.turn_outlives) {
        outlive(lua, &thread);
    }
    crate::api::sandbox::inherit(lua, &thread)?;
    Ok(thread)
}

/// The environment of the function at the bottom of the running stack.
fn running_script_env(lua: &Lua) -> Option<Table> {
    let mut base = None;
    for level in 0.. {
        let Some(env) = lua.inspect_stack(level, |d| {
            let source = d.source();
            let script = source.what != "C"
                && !(source.source)
                    .is_some_and(|s| s.trim_start_matches('=').starts_with("[rook]"));
            script.then(|| d.function().environment()).flatten()
        }) else {
            break;
        };
        base = env.or(base);
    }
    base
}

/// Each thread's current wait generation (weak keys, so entries go with
/// their thread). A timer resumes a thread at most once per generation;
/// resuming it another way starts a new one, which drops older timers
/// instead of letting them resume the thread a second time.
fn epochs(lua: &Lua) -> mlua::Result<Table> {
    if let Some(t) = lua.named_registry_value::<Option<Table>>("rook.thread_epochs")? {
        return Ok(t);
    }
    let t = lua.create_table()?;
    let mt = lua.create_table()?;
    mt.raw_set("__mode", "k")?;
    t.set_metatable(Some(mt))?;
    lua.set_named_registry_value("rook.thread_epochs", t.clone())?;
    Ok(t)
}

/// Start a new wait generation for `thread`, returning it for the timer's
/// job. `None` when the generation can't be recorded, which keeps the
/// timer working without the check.
pub fn next_epoch(lua: &Lua, thread: &Thread) -> Option<u64> {
    let epoch = with_world(lua, |w| {
        w.resume_epoch += 1;
        w.resume_epoch
    });
    match epochs(lua).and_then(|t| t.raw_set(thread.clone(), epoch)) {
        Ok(()) => Some(epoch),
        Err(_) => None,
    }
}

/// Drop `thread`'s wait generation: a resume by any other route ends the
/// wait it was recorded for.
pub(crate) fn clear_epoch(lua: &Lua, thread: &Thread) {
    if let Ok(t) = epochs(lua) {
        let _ = t.raw_set(thread.clone(), LuaValue::Nil);
    }
}

/// Whether a job may resume its thread: a timer only while its generation
/// is still current. Claiming clears it, so the next wait starts afresh.
pub(crate) fn claim_epoch(lua: &Lua, thread: &Thread, epoch: Option<u64>) -> bool {
    let Ok(t) = epochs(lua) else {
        return true;
    };
    let current: Option<u64> = t.raw_get(thread.clone()).unwrap_or(None);
    if let Some(epoch) = epoch
        && current != Some(epoch)
    {
        return false;
    }
    let _ = t.raw_set(thread.clone(), LuaValue::Nil);
    true
}

/// Whether `thread` belongs to a stopped script: the one that made it with
/// `task.*`, or else the one of the function at the bottom of its stack.
pub(crate) fn stopped_thread(lua: &Lua, thread: &Thread) -> bool {
    (of_stopped_script(lua, thread) && !outlives(lua, thread)) || runs_stopped_callback(lua, thread)
}

fn runs_stopped_callback(lua: &Lua, thread: &Thread) -> bool {
    with_world(lua, |w| w.invoked_stopped)
        && luau_helper(
            lua,
            "thread_callbacks",
            r#"
            local info, insert = debug.info, table.insert
            return function(co)
                local found, called = {}, nil
                for level = 0, 1000 do
                    local f = info(co, level, "f")
                    if f == nil then break end
                    local source, name = info(co, level, "sn")
                    if called and source == "[rook] BindableFunction.Invoke" and name == "call" then
                        insert(found, called)
                    end
                    called = f
                end
                return found
            end
            "#,
        )
        .and_then(|f| f.call::<Vec<Function>>(thread.clone()))
        .is_ok_and(|found| found.iter().any(|f| stopped_function(lua, f)))
}

fn of_stopped_script(lua: &Lua, thread: &Thread) -> bool {
    with_world(lua, |w| w.scripts_stopped > 0)
        && thread_env(lua, thread).is_some_and(|env| crate::api::scripts::is_stopped_env(lua, env))
}

fn outlives(lua: &Lua, thread: &Thread) -> bool {
    lua.named_registry_value::<Table>("rook.outliving_threads")
        .and_then(|t| t.raw_get::<bool>(thread.clone()))
        .unwrap_or(false)
}

pub(crate) fn thread_env(lua: &Lua, thread: &Thread) -> Option<Table> {
    let owner = lua
        .named_registry_value::<Table>("rook.thread_owners")
        .and_then(|t| t.raw_get::<Option<Table>>(thread.clone()));
    if let Ok(Some(env)) = owner {
        return Some(env);
    }
    let base = luau_helper(
        lua,
        "thread_base",
        r#"
        local info = debug.info
        return function(co)
            local base
            for level = 0, 1000 do
                local f = info(co, level, "f")
                if f == nil then break end
                base = f
            end
            return base
        end
        "#,
    )
    .and_then(|f| f.call::<Option<Function>>(thread.clone()));
    base.ok().flatten()?.environment()
}

/// The function a Luau chunk returns, loaded once and kept in the registry
/// under `rook.<name>`.
fn luau_helper(lua: &Lua, name: &str, source: &str) -> mlua::Result<Function> {
    let key = format!("rook.{name}");
    if let Some(f) = lua.named_registry_value::<Option<Function>>(&key)? {
        return Ok(f);
    }
    let f: Function = lua
        .load(source)
        .set_name(format!("=[rook] {name}"))
        .call(())?;
    lua.set_named_registry_value(&key, f.clone())?;
    Ok(f)
}

fn run_handler(lua: &Lua, handler: Handler, args: Vec<LuaValue>) {
    match handler {
        Handler::Call(f) => {
            if let Err(e) = spawn(lua, f, MultiValue::from_vec(args)) {
                with_world(lua, |w| {
                    w.push_log(MessageType::Error, lua_error_message(&e))
                });
            }
        }
        Handler::Outliving(f) => match outliving_thread(lua, f) {
            Ok(thread) => resume(lua, &thread, MultiValue::from_vec(args)),
            Err(e) => with_world(lua, |w| {
                w.push_log(MessageType::Error, lua_error_message(&e));
            }),
        },
        Handler::Resume(thread) => resume(lua, &thread, MultiValue::from_vec(args)),
    }
}
