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

## Cancellation

`task.cancel(thread)` closes the thread and drops its queued resumptions,
so a cancelled `task.defer` or `task.delay` never runs and the thread reads
`dead` (creator-docs `task.cancel`).

- Cancelling the currently running thread raises an error.
- A thread that cannot be closed, such as one in an error state, raises
  the close error instead of being silently dropped.

A wait resumes its thread once.
Resuming the thread another way first,
with `task.spawn`, `task.defer` or an event, ends that wait: its timer is
dropped rather than resuming the thread again and cutting its next wait
short (Inference; `resuming_a_waiting_thread_ends_its_wait`).
