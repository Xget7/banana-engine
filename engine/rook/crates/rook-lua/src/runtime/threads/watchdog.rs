//! The script timeout and heap limit: Luau code that runs too long
//! without yielding is stopped with Roblox's error, and code that grows
//! the heap past the limit with Luau's out-of-memory error. A script that
//! catches either error meets it again at its next call or loop.
//!
//! The interrupt runs at every call and loop back edge, so it is a plain C
//! function (an mlua closure made loops 3x slower) that reads the clock
//! and heap size every 1024th time, and at once after a large allocation.
//! The heap isn't limited by mlua's
//! allocator because then mlua protects every string, table and userdata
//! the engine creates, which made each `inst.Name` read 300 ns slower.
//!
//! Its unsafe code only installs the function, reads the heap size,
//! collects garbage, reads which chunk runs and raises errors.

#![allow(unsafe_code)]

use std::cell::Cell;
use std::ffi::{CStr, c_int};
use std::time::{Duration, Instant};

use mlua::{Lua, ffi};

use crate::runtime::ctx::{ApiResult, ScriptError};

const TIMEOUT: &str = "Script timeout: exhausted allowed execution time";
/// Luau's own message for a failed allocation.
const OUT_OF_MEMORY: &str = "not enough memory";

const CHECK_EVERY: u32 = 1024;
const ENGINE_CHECKS: u32 = 100_000;
const COLLECT_PAUSE: Duration = Duration::from_secs(1);
const TRIES_PER_TURN: u32 = 2;
const FULL_TURNS: u32 = 2;

#[derive(Clone, Copy)]
struct Limits {
    timeout: Option<Duration>,
    heap: usize,
}

#[derive(Clone, Copy)]
struct Turn {
    id: u64,
    deadline: Option<Instant>,
    expired: bool,
    engine_checks: u32,
}

impl Turn {
    const NONE: Self = Self {
        id: 0,
        deadline: None,
        expired: false,
        engine_checks: 0,
    };

    fn lasting(timeout: Duration) -> Self {
        let id = LAST_TURN.get().wrapping_add(1);
        LAST_TURN.set(id);
        Self {
            id,
            deadline: Instant::now().checked_add(timeout),
            ..Self::NONE
        }
    }
}

#[derive(Clone, Copy)]
struct Collections {
    turns: u32,
    turn: u64,
    in_turn: u32,
    next: Option<Instant>,
}

impl Collections {
    const NONE: Self = Self {
        turns: 0,
        turn: 0,
        in_turn: 0,
        next: None,
    };

    fn may_collect(self) -> bool {
        let tries_left = if self.turn == TURN.get().id {
            self.in_turn < TRIES_PER_TURN
        } else {
            self.turns < FULL_TURNS
        };
        tries_left || self.next.is_none_or(|next| Instant::now() >= next)
    }

    fn failed(self, pause: Duration) -> Self {
        let turn = TURN.get().id;
        let same = self.turns > 0 && self.turn == turn;
        Self {
            turns: self.turns.saturating_add(u32::from(!same)),
            turn,
            in_turn: if same {
                self.in_turn.saturating_add(1)
            } else {
                1
            },
            next: Instant::now().checked_add(pause),
        }
    }
}

thread_local! {
    static LIMITS: Cell<Limits> = const { Cell::new(Limits { timeout: None, heap: 0 }) };
    static TURN: Cell<Turn> = const { Cell::new(Turn::NONE) };
    static LAST_TURN: Cell<u64> = const { Cell::new(0) };
    static IN_TURN: Cell<bool> = const { Cell::new(false) };
    static OUTERMOST_DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    static TIMEOUTS: Cell<u64> = const { Cell::new(0) };
    static COLLECTIONS: Cell<Collections> = const { Cell::new(Collections::NONE) };
    /// Interrupts until the clock is next read.
    static COUNTDOWN: Cell<u32> = const { Cell::new(CHECK_EVERY) };
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    // SAFETY: the callbacks belong to the VM's global state, which the
    // function only writes one field of.
    unsafe {
        lua.exec_raw::<()>((), |state| {
            (*ffi::lua_callbacks(state)).interrupt = Some(interrupt);
        })
    }
}

/// Run `f` with a deadline `timeout` from now and a heap limit of
/// `heap_limit` bytes (0: none); nested calls get their own and the outer
/// one's comes back afterwards.
pub(crate) fn guarded<R>(timeout: Duration, heap_limit: usize, f: impl FnOnce() -> R) -> R {
    let limits = LIMITS.replace(Limits {
        timeout: Some(timeout),
        heap: heap_limit,
    });
    let turn = TURN.replace(Turn::lasting(timeout));
    let in_turn = IN_TURN.replace(false);
    let r = f();
    LIMITS.set(limits);
    IN_TURN.set(in_turn);
    resume_turn(turn);
    r
}

pub(crate) fn turn<R>(f: impl FnOnce() -> R) -> R {
    let Some(timeout) = LIMITS.get().timeout else {
        return f();
    };
    let outer = TURN.replace(Turn::lasting(timeout));
    let nested = IN_TURN.replace(true);
    let outermost = OUTERMOST_DEADLINE.get();
    if !nested {
        OUTERMOST_DEADLINE.set(TURN.get().deadline);
    }
    let r = f();
    OUTERMOST_DEADLINE.set(outermost);
    if TURN.get().expired {
        TIMEOUTS.set(TIMEOUTS.get() + 1);
    }
    IN_TURN.set(nested);
    resume_turn(if nested {
        outer
    } else {
        Turn::lasting(timeout)
    });
    r
}

fn resume_turn(turn: Turn) {
    TURN.set(turn);
    if turn.expired {
        COUNTDOWN.set(1);
    }
}

pub(crate) fn overran() -> bool {
    let overran = IN_TURN.get()
        && OUTERMOST_DEADLINE
            .get()
            .is_some_and(|deadline| Instant::now() > deadline);
    if overran {
        let mut turn = TURN.get();
        turn.expired = true;
        TURN.set(turn);
        COUNTDOWN.set(1);
    }
    overran
}

pub(crate) fn timeouts() -> u64 {
    TIMEOUTS.get()
}

pub(crate) fn check(lua: &Lua) -> ApiResult<()> {
    if !counted_down() {
        return Ok(());
    }
    let breach = breach(|| {
        let limit = LIMITS.get().heap;
        limit > 0
            && lua.used_memory() > limit
            && (lua.gc_collect().is_err() || lua.used_memory() > limit)
    });
    match breach {
        Some(message) => Err(ScriptError(message.into())),
        None => Ok(()),
    }
}

pub(crate) fn check_size(bytes: usize) -> ApiResult<()> {
    let limit = LIMITS.get().heap;
    if limit > 0 && bytes > limit {
        return Err(ScriptError(OUT_OF_MEMORY.into()));
    }
    Ok(())
}

fn counted_down() -> bool {
    let left = COUNTDOWN.get().saturating_sub(1);
    COUNTDOWN.set(left);
    left == 0
}

fn breach(over_heap: impl FnOnce() -> bool) -> Option<&'static str> {
    let mut turn = TURN.get();
    if !turn.expired && turn.deadline.is_some_and(|d| Instant::now() > d) {
        turn.expired = true;
        TURN.set(turn);
    }
    let message = if turn.expired {
        TIMEOUT
    } else if over_heap() {
        OUT_OF_MEMORY
    } else {
        COUNTDOWN.set(CHECK_EVERY);
        return None;
    };
    COUNTDOWN.set(1);
    Some(message)
}

unsafe extern "C-unwind" fn interrupt(state: *mut ffi::lua_State, gc: c_int) {
    // Garbage-collection interrupts (gc >= 0) can't raise errors.
    if gc >= 0 {
        let limit = LIMITS.get().heap;
        // SAFETY: reading the heap size only reads the global state.
        if limit > 0 && unsafe { heap_bytes(state) } > limit {
            COUNTDOWN.set(1);
        }
        return;
    }
    if !counted_down() {
        return;
    }
    // SAFETY: the VM is between instructions, where it may collect.
    let Some(message) = breach(|| unsafe { over_heap(state) }) else {
        return;
    };
    // SAFETY: reads the running function's chunk name.
    if unsafe { runs_engine_chunk(state) } {
        let mut turn = TURN.get();
        turn.engine_checks += 1;
        TURN.set(turn);
        if turn.engine_checks < ENGINE_CHECKS {
            return;
        }
    }
    // SAFETY: an interrupt may raise a Lua error; no Rust value with a
    // destructor is alive in this frame.
    unsafe {
        ffi::lua_pushlstring(state, message.as_ptr().cast(), message.len());
        ffi::lua_error(state);
    }
}

unsafe fn over_heap(state: *mut ffi::lua_State) -> bool {
    let limit = LIMITS.get().heap;
    // SAFETY: the caller passes a live state.
    let over = || limit > 0 && unsafe { heap_bytes(state) } > limit;
    if !over() {
        return false;
    }
    let collections = COLLECTIONS.get();
    if !collections.may_collect() {
        return true;
    }
    let started = Instant::now();
    // SAFETY: the caller stands where the VM may collect.
    unsafe { ffi::lua_gc(state, ffi::LUA_GCCOLLECT, 0) };
    if !over() {
        COLLECTIONS.set(Collections::NONE);
        return false;
    }
    let pause = COLLECT_PAUSE.max(started.elapsed() * 10);
    COLLECTIONS.set(collections.failed(pause));
    true
}

unsafe fn runs_engine_chunk(state: *mut ffi::lua_State) -> bool {
    // SAFETY: a zeroed lua_Debug is what lua_getinfo fills in, and the
    // source it points to belongs to the running function.
    unsafe {
        let mut ar: ffi::lua_Debug = std::mem::zeroed();
        ffi::lua_getinfo(state, 0, c"s".as_ptr(), &raw mut ar) != 0
            && !ar.source.is_null()
            && CStr::from_ptr(ar.source).to_bytes().starts_with(b"=[rook]")
    }
}

/// The VM's heap size in bytes.
unsafe fn heap_bytes(state: *mut ffi::lua_State) -> usize {
    // SAFETY: the caller passes a live state.
    let (kb, b) = unsafe {
        (
            ffi::lua_gc(state, ffi::LUA_GCCOUNT, 0),
            ffi::lua_gc(state, ffi::LUA_GCCOUNTB, 0),
        )
    };
    usize::try_from(kb).unwrap_or(0) * 1024 + usize::try_from(b).unwrap_or(0)
}
