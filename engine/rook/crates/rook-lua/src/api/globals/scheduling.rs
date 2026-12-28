//! Waiting and threads: the legacy `wait`, `delay` and `spawn`, and the
//! `task` library. Legacy timing details (minimum wait, spawn delay) are
//! Inference.

use super::*;
use crate::runtime::scheduler::MAX_DEFER_DEPTH;

pub(super) fn now(lua: &Lua) -> f64 {
    with_world(lua, |w| w.scheduler.now())
}

/// A wait's duration argument `i` (`default` when missing). Roblox keeps
/// it as a 32-bit float, and one that doesn't fit there (`math.huge`,
/// anything past about 3.4e38, NaN) waits as 0, one step (measured on
/// `wait`, `delay`, `task.wait` and `task.delay`, Studio 0.747); 1e20
/// really waits. Games park loops on `wait(math.huge)` and rely on it.
fn seconds(a: &Args, i: usize, default: f64) -> ApiResult<f64> {
    let t = a.number_or(i, default)?;
    Ok(if (t as f32).is_finite() { t } else { 0.0 })
}

/// `wait(t)`: legacy scheduler, at least [`LEGACY_MIN_WAIT`].
pub(super) fn wait(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "wait");
    let t = seconds(&a, 0, LEGACY_MIN_WAIT)?.max(LEGACY_MIN_WAIT);
    let thread = lua.current_thread();
    let epoch = crate::runtime::threads::next_epoch(lua, &thread);
    with_world(lua, |w| {
        let since = w.scheduler.now();
        w.scheduler.schedule(
            Queue::Legacy,
            t,
            Job::Resume {
                thread,
                args: Vec::new(),
                wait: WaitKind::Legacy { since },
                epoch,
            },
        );
    });
    Ok(Outcome::Yield)
}

/// `delay(t, f)`: call `f(elapsed, time())` after `t` seconds.
pub(super) fn delay(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "delay");
    let t = seconds(&a, 0, 0.0)?.max(LEGACY_MIN_WAIT);
    let thread = crate::runtime::threads::thread_for(lua, a.function(1)?)?;
    with_world(lua, |w| {
        let since = w.scheduler.now();
        w.scheduler.schedule(
            Queue::Legacy,
            t,
            Job::Resume {
                thread,
                args: Vec::new(),
                wait: WaitKind::Legacy { since },
                epoch: None,
            },
        );
    });
    Outcome::ret(lua, ())
}

/// `spawn(f)`: call `f(elapsed, time())` on the next legacy step.
pub(super) fn legacy_spawn(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "spawn");
    let thread = crate::runtime::threads::thread_for(lua, a.function(0)?)?;
    with_world(lua, |w| {
        let since = w.scheduler.now();
        w.scheduler.schedule(
            Queue::Legacy,
            LEGACY_MIN_WAIT,
            Job::Resume {
                thread,
                args: Vec::new(),
                wait: WaitKind::Legacy { since },
                epoch: None,
            },
        );
    });
    Outcome::ret(lua, ())
}

/// `task.*` accepts a function or a thread.
pub(super) fn thread_arg(lua: &Lua, a: &Args, i: usize) -> ApiResult<Thread> {
    match a.get(i) {
        LuaValue::Function(f) => Ok(crate::runtime::threads::thread_for(lua, f.clone())?),
        LuaValue::Thread(t) => Ok(t.clone()),
        _ => Err(ScriptError(format!(
            "invalid argument #{} to '{}' (function or thread expected)",
            i + 1,
            a.member().1
        ))),
    }
}

pub(super) fn task_wait(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "wait");
    // Without a duration, resume on the next Heartbeat (creator-docs task.wait).
    let t = seconds(&a, 0, 0.0)?.max(0.0);
    let thread = lua.current_thread();
    let epoch = crate::runtime::threads::next_epoch(lua, &thread);
    with_world(lua, |w| {
        let since = w.scheduler.now();
        w.scheduler.schedule(
            Queue::Task,
            t,
            Job::Resume {
                thread,
                args: Vec::new(),
                wait: WaitKind::Task { since },
                epoch,
            },
        );
    });
    Ok(Outcome::Yield)
}

pub(super) fn task_spawn(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "spawn");
    let thread = thread_arg(lua, &a, 0)?;
    // Resuming now ends any wait the thread was in.
    crate::runtime::threads::clear_epoch(lua, &thread);
    resume(lua, &thread, MultiValue::from_vec(a.rest(1)));
    Outcome::ret(lua, thread)
}

pub(super) fn task_defer(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "defer");
    let thread = thread_arg(lua, &a, 0)?;
    let job = Job::Resume {
        thread: thread.clone(),
        args: a.rest(1),
        wait: WaitKind::None,
        epoch: None,
    };
    with_world(lua, |w| {
        if !w.scheduler.defer_nested(job) {
            w.push_log(
                MessageType::Error,
                format!(
                    "Maximum re-entrancy depth ({MAX_DEFER_DEPTH}) exceeded calling task.defer"
                ),
            );
        }
    });
    Outcome::ret(lua, thread)
}

pub(super) fn task_delay(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "delay");
    let t = seconds(&a, 0, 0.0)?.max(0.0);
    let thread = thread_arg(lua, &a, 1)?;
    let epoch = crate::runtime::threads::next_epoch(lua, &thread);
    let job = Job::Resume {
        thread: thread.clone(),
        args: a.rest(2),
        wait: WaitKind::None,
        epoch,
    };
    with_world(lua, |w| w.scheduler.schedule(Queue::Task, t, job));
    Outcome::ret(lua, thread)
}

pub(super) fn task_cancel(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "cancel");
    if a.is_empty() {
        return Err("missing argument #1 to 'cancel' (thread expected)".into());
    }
    let LuaValue::Thread(thread) = a.get(0).clone() else {
        return Err(a.wrong(0, "thread"));
    };
    // Confirmed (creator-docs task.cancel): the running thread can't be
    // cancelled, and cancelling it raises.
    if thread.to_pointer() == lua.current_thread().to_pointer() {
        return Err("cannot cancel thread".into());
    }
    // Closing a suspended coroutine stops it for good.
    crate::runtime::threads::cancel(lua, &thread)?;
    Outcome::ret(lua, ())
}
