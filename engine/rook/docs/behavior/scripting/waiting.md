# Waiting

Checked against Studio 0.747 on 2026-11-11.

`wait`, `delay`, `task.wait` and `task.delay` keep their duration as a
32-bit float (`rook_lua::api::globals::scheduling`).

- A duration that doesn't fit one waits as 0, so it lasts one step:
  `math.huge`, `-math.huge`, NaN and anything past about 3.4e38 (3.4e38
  waits, 3.5e38 doesn't).
- A long one that fits really waits: `wait(1e20)` never comes back in a
  session.
- Games park loops on it: `repeat wait(math.huge) until on` checks `on`
  every step.

## Where in the frame

Two Play sessions on Studio 0.751.0.7511598 (2026-12-22, Join13, immediate signals) recorded which frame signals had fired when each kind of wait resumed, on server and client.
All four captures fit one order, and `Runtime::step_heartbeat` holds the part around `Heartbeat`.

1. `wait` threads resume before `PreAnimation`.
2. `task.wait` and `task.delay` threads resume after the `PostSimulation` handlers and before the `Heartbeat` handlers.
3. The `Heartbeat` handlers and the threads in `Heartbeat:Wait()` run.
4. Work the resumed `task` threads deferred runs after the `Heartbeat` handlers.
5. `LogService.MessageOut` handlers hear the messages logged so far, see [MessageOut timing](log-service.md#messageout-timing).

The order among legacy `wait`, `delay` and `spawn` threads is an exception: Rook resumes them at one point, and Studio's order varies between runs (compared 2026-12-22).

A `Heartbeat:Wait()` called right after `task.wait()` therefore returns in the same frame.
Threads due in the same frame all resume before any work they defer, for `task.wait`, `task.delay`, `wait`, `delay` and `spawn` alike.
A `task.wait()` called in `PreAnimation`, `Stepped`, `PreSimulation` or `PostSimulation` returns in the same frame, and one called in `Heartbeat` returns in the next.
The engine tests `server_threads_resume_where_studio_resumes_them` and `client_threads_resume_where_studio_resumes_them` replay the probe against those rows.
The harness holds the captures in `out/relay-coverage/scheduler-phase` and `out/relay-coverage/message-phase`.

`PostSimulation` gives its step in single precision, `0.01666666753590107` at 60 Hz (measured on both sides in the harness's `out/relay-coverage/world-batches/night1/spin-scale` and `spin-scale-fixed`).
Rook does the same for `PreAnimation` and `PreSimulation`, which are parts of the same simulated step (Inference), and gives `Heartbeat` and the render signals in double precision.
`time()` advances by the single-precision step, so it reads `0.050000003` after three frames at 60 Hz (set `physics-clock`, rows `BE-004 step`, both sessions).

`Connect`, `Once` and `Wait` on `RunService.RenderStepped` raise `RenderStepped event can only be used from local scripts` on the server, while `BindToRenderStep` succeeds there (`BindToRenderStep` measured in the harness's `out/relay-coverage/qual20-tweens/clock-extra`, the rest in `message-phase`).
`Connect` and `Once` on `PreRender` succeed on the server, where it never fires.
`Connect` takes nil or a number for the function and raises for other values (Studio 0.751, set `runtime-network`, rows `BE-409 connect nothing` and `connect number`).
`ConnectParallel` on either signal, on both sides, raises `Event.ConnectParallel: The calling script must be rooted under an Actor.` for a script outside an Actor.

Studio does not resume `wait`, `delay` and `spawn` threads at one fixed point.
In `message-phase` some of the six samples of each came between other frame signals, in both sessions and on both sides.
Rook always resumes them before `PreAnimation`, a point every capture has.

## Deferred work

`task.defer(f, ...)` queues a function or thread to run at the end of the
current resumption point, after the code already running, instead of
running it immediately as `task.spawn` does (creator-docs `task.defer`).

- The deferred queue is first in, first out.
  Work deferred while the queue
  drains runs later in the same drain, after what was already queued.
- A deferred job that yields leaves the rest of the queue to run; it
  resumes at its next resumption point like any other thread.
- Deferred signal handlers share the queue with `task.defer`, so they keep
  the order they were queued in.
- A chain stops after 80 links: the 81st `task.defer` queues nothing,
  still returns the thread and warns
  `Maximum re-entrancy depth (80) exceeded calling task.defer`.
  `task.spawn` inside the chain keeps its place, and `task.wait` starts a
  new chain (measured in Studio 0.751 Play, immediate signals, probe
  `deferredtools`).
  Deferred event handlers count as links too: a `BindableEvent` that fires
  itself runs 80 handlers (Studio 0.751, probe `runtime-deferred`, deferred
  signals). Studio's warning for that case is unmeasured.

## Immediate signals

With `Immediate` signal behavior a handler runs inside the call that fired it.

- One connection runs at most 6 nested calls.
  The limit is per connection, so a chain through different events or `Once` reconnections goes further (Studio 0.751, client and server, rows `BE-409`, sets `depth87`, `cycles87` and `keys87`).
- A chain through distinct events reaches 128 calls in Studio 0.751 (set `chain87`).
  Its limit beyond 128 is unmeasured.
- Rook has no total depth limit of its own.
  Luau's C call limit ends a native chain at 199 `BindableEvent` calls, or 99 when each link writes a property.
  Studio past 16 such writes is unmeasured, and so is its error text.
- The release build completes 128 calls and ends longer chains with Luau's own error, without exhausting the engine's stack, in a Chrome Worker, in Node with a 450 KB stack and in a native thread with a 1 MB stack.
- Once the outermost resumption passes the script timeout, later handlers in the chain don't run and the timeout error is raised.
  This is Rook's own guard against connections that branch without end.

## Cancellation

`task.cancel(thread)` closes the thread and drops its queued resumptions,
so a cancelled `task.defer` or `task.delay` never runs and the thread reads
`dead` (creator-docs `task.cancel`).

- Cancelling the currently running thread raises `cannot cancel thread`. The argument errors of
  `task` and a dot call of `Connect` read as in Studio 0.751 (rows `BE-409`, set `runtime-network`).
- A thread that cannot be closed, such as one in an error state, raises
  the close error instead of being silently dropped.

A wait resumes its thread once.
Resuming the thread another way first,
with `task.spawn`, `task.defer` or an event, ends that wait: its timer is
dropped rather than resuming the thread again and cutting its next wait
short (Inference; `resuming_a_waiting_thread_ends_its_wait`).
