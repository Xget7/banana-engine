# Log service

Checked against Studio 0.751 on 2026-12-22.

On 2026-12-20, two Studio 0.751.0.7511598 Play sessions in Glasswake-API
measured structured errors and events in ordinary server and client scripts.
Banana Harness stores the fixtures and raw traces under
`out/relay-coverage/world-batches/log-events` and `local-denials`.
Two more Play sessions on 2026-12-21 measured uncaught errors,
`printidentity`, arguments and contexts on both sides.
Their raw traces are in `out/relay-coverage/qual20-logs/studio1` and `studio2`,
and the Rook comparisons are in `out/relay-coverage/qual21-logs` and
`qual22-logs`.
Other behavior below uses the Creator Hub snapshot and native tests.

The history lives in `crates/rook-lua/src/runtime/log_history.rs` and the
service's Luau in `crates/rook-lua/src/api/luau/logging.luau`.
The Creator Hub page is the
[LogService class reference](https://create.roblox.com/docs/en-us/reference/engine/classes/LogService)
(local copy SHA-256
`aa66d5d57b5a1ca7d5a593b7e8b2fb3802ff37b24d12e07890ffe000a2f5799a`).

## History

`LogService:GetLogHistory()` returns an array of tables, oldest entry first,
with at most 512 entries (Confirmed: Creator Hub).

- `message` is the rendered text.
- `messageType` is the `Enum.MessageType` of the entry
  (`MessageOutput`, `MessageInfo`, `MessageWarning` or `MessageError`).
- `timestamp` is a number of seconds, measured from the host's wall clock
  since the Unix epoch (the Creator Hub says only "in seconds").
- A structured entry also has `context`, a dictionary with string keys,
  and `logger`, the full path of the logger that emitted it.
- `print`, warnings, child logger errors, `Info`, `Output` and `Warn` are recorded.
  The history belongs to one DataModel and survives the host draining its
  output queue.
- The returned tables are copies: changing a row or a `context` value does
  not change the history, and the next call builds new rows and copies each
  context again.
- Studio did not show an `Info` entry to `GetLogHistory` in the statement
  after the call, and showed it after `task.wait()`.
  The history shows new entries when their messages are delivered, see [MessageOut timing](#messageout-timing).
- Entries not shown yet do not push shown ones out, and at most 512 of them
  are held (Inference).

## Clearing

`LogService:ClearOutput()` empties the history, so later calls return only
entries logged after it (Confirmed: Creator Hub).
It also drops entries the history has not shown yet (Inference).
A snapshot already returned by `GetLogHistory` keeps its entries.

## MessageOut timing

Two Play sessions per side on Studio 0.751.0.7511598 (2026-12-22, Join13, immediate signals) gave the same rows on server and client.
The harness holds them in `out/relay-coverage/log-timing`.

- `print`, `warn` and an uncaught error run no `MessageOut` handler before they return, and neither does the next `task.defer`.
- The handlers have run once `task.wait()` returns, in the order the messages were logged, the newest connection first.
- `GetLogHistory` shows no row for a message inside its own `MessageOut` handler, and shows it once `task.wait()` returns.
- A message printed in `PreSimulation` or `PostSimulation` is not in the history for that frame's `Heartbeat` handlers.
  One printed in `Heartbeat` is there for the next frame's.
- A message printed inside a `MessageOut` handler reaches no handler and gets no history row.

`out/relay-coverage/message-phase` holds a second probe, two sessions per side, that reads where in the frame the handlers run.

- They run after the `Heartbeat` handlers, and on the client also after the `RenderStepped` and `PreRender` handlers.
  A message printed in a render handler is delivered in that same render step.
- What a handler prints, spawns or raises before it returns is dropped, and so is what an event it fires prints.
  It still reaches the host output.
- What a handler prints from deferred work, or after it waits, is delivered like any other message.
- `TestService:Message` and `print` share the delivery.
- `MessageOut` on a logger fires inside the logging call.
- A `task.wait()` that starts and returns in one frame sees no delivery.
- What a place's scripts log as they first start is in the history when their first `task.wait()` returns (`script-start`).

Rook queues each message and delivers the queue at those points and after the first scripts start (`Runtime::deliver_messages`).
Inferences without a capture:

- With deferred signals, what the deferred handlers log is dropped, as with immediate ones.
- Messages from `FunctionalTest` wait for the same delivery.

The engine test `messages_reach_handlers_and_history_when_studio_delivers_them` replays the first probe on both sides, and `messages_arrive_after_heartbeat_and_after_the_render_signals` the second.

## Structured logging and MessageOut

`Info`, `Warn`, `Error`, `Output` and `Log` take an optional context table
whose string keys fill `{key}` placeholders in the message
(`{{` and `}}` are literal braces).
Without a context table the message is kept as written, braces included.
A placeholder is replaced with `tostring` of the original value, and numeric
context keys fill no placeholder.

| Context value | Stored as |
| --- | --- |
| Number, string, boolean, `Vector3`, `EnumItem` | The value |
| Table | A copy without its metatable |
| Instance | Its full name |
| Logger | `Logger` |
| Function | `<function>` |
| Anything else | `tostring` of it (Creator Hub, not measured) |

Numeric keys are cut to a whole number and stored as strings, so `1.5`
becomes `"1"`.
A string key wins over a numeric key with the same text, and keys of other
types are dropped.

`Log` takes an `Enum.MessageType` item, its name or its number.
Other levels raise `Unable to cast <type> to MessageType`, and a nil level
raises `Argument 2 missing or nil`.
Messages that are not strings and contexts that are not tables are accepted.
Rook stores `tostring` of the message and ignores the context (Inference: the
probe measured only that the calls succeed).

`LogService.MessageOut` passed a table as its context in every measured case.
Rook passes an empty one when the message has no context (Inference: only its
type was measured, and the Creator Hub says nil).
Messages logged by `TestService` and `FunctionalTest`, and `MessageOut` on a
logger, still pass nil when there is no context.

The service and child logger differ for `Error` and `Log(MessageError, ...)`.

| Receiver | Result under pcall | History | MessageOut |
| --- | --- | --- | --- |
| LogService | Raises a table | No entry | No event |
| Child logger | Returns nil | One entry | Child, parent logger and service |

The two `Info` controls returned normally and each produced a history
entry and a service event.
The child control also reached the parent and
child listeners.
A caught service error leaves nothing in Rook's host output either
(Inference: the Creator Hub describes the history as the messages the Output
window displays, and Studio's history omits it).

The raised table's `stack` is `Stack Begin`, one `Script 'name', Line n` line
for each script frame and `Stack End`.
Rook's own frames are dropped, as in its script error reports.

## Uncaught errors and printidentity

An uncaught error adds separate rows to the history and fires `MessageOut`
once for each: the message as `MessageError`, then `Stack Begin`, the stack
frames and `Stack End` as `MessageInfo`.
The probe skipped the frame rows, so their level and their one row per frame
are an inference.
An uncaught service error keeps its context on the message row and event.
An uncaught plain table is reported as `MessageInfo`, and the event's text
shows its contents: Studio sent `{["message"] = BPq20-table}` for
`error({message = "BPq20-table"})`.
Only that table with one string key was measured.
For other tables Rook separates entries with `, `, writes other keys as
`[1]`, expands nested tables and marks a cycle with
`*** cycle table reference detected ***` (Inference).
It stops at 16 levels and about 16 KiB, and runs no script metamethods
(Approximation).
Rook's history row and host output keep `table: 0x...`.
Studio's history had no row with the event's text, and what its row says was
not captured.
Rook's host output still holds one error entry with the stack in its text.

`printidentity` fires one `MessageOutput` event.

Rook fires events for at most 100 uncaught errors in a frame (Approximation).
This stops a `MessageOut` handler that waits and then fails from multiplying its own reports.
Errors past the limit still reach the history and the host output.

## Logger limits

Rook allows 1024 live loggers and a full path of 1024 bytes (Approximation:
the Creator Hub says both are bounded and gives no numbers).
At the logger limit `GetLogger` collects garbage before it refuses, so
loggers whose references are gone never count against the limit.

## GetLogHistoryAsync

The Creator Hub declares `LogService:GetLogHistoryAsync(user: User): Array`.
Reflection lists `user` as `d:User`, returns `g:Array`, tags it `Yields` and
gives it no security level.
The page says it returns the log history of a Team Test participant's client
or of the Team Test server, at most the 512 most recent entries, in the same
format as `GetLogHistory`, and that it is only available from a
participant's client during a Team Test.
`User.fromId(0)` asks for the server's history.

Two local Play sessions in Studio 0.751.0.7511598 on 2026-12-21 returned
`RemoteLogsUnavailable` without yielding on server and client for every
tested numeric ID, including the local ID, zero, a fraction and a negative
number.
A Player instance and a string failed conversion to User.
`true` and `false` returned `RemoteLogsUnavailable` in a later pair of local two-player sessions on both sides.
Rook
follows these local denials.
Local scripts can read their own history with
`GetLogHistory`.

Studio returned `RemoteLogsUnavailable` for the numeric control 123 and
`Argument 1 missing or nil` for omitted and nil inputs in the local world.

## Not implemented

- Another Team Test participant's history, including the server's from a
  client: Rook runs one DataModel per runtime and has no channel to another
  one's history.
- `MessageOut` for errors the engine logs outside a script thread, such as
  compile errors.

## Tests

In `rook-lua`'s `tests::scripting::logging`:

- `get_log_history_snapshots_in_order`
- `get_log_history_keeps_its_snapshot_across_clear`
- `history_shows_a_row_after_the_next_resumption` (and the engine's `scripting::frame_order` tests),
  `clearing_drops_rows_the_history_has_not_shown` and
  `unshown_rows_do_not_evict_shown_ones`
- `get_log_history_async_checks_arguments_and_side`
- `get_log_history_async_is_client_only`
- `uncaught_errors_fire_message_out_and_split_the_stack`,
  `uncaught_plain_tables_are_reported_at_info_level`,
  `uncaught_plain_tables_show_their_contents_in_message_out`,
  `table_error_text_is_bounded_and_runs_no_script_code`,
  `raising_a_table_keeps_the_error_global_and_its_value`,
  `a_caught_service_error_lends_no_context_to_a_later_error`,
  `split_error_rows_keep_the_history_limit`,
  `a_failing_message_out_handler_does_not_report_itself_forever` and
  `printidentity_fires_message_out`
- `measured_log_arguments_match_studio` and `measured_contexts_match_studio`
- `uncaught_service_errors_are_reported_once`,
  `structured_error_stacks_hold_only_script_frames` and
  `logger_limit_counts_only_live_loggers`
- `log_history_is_bounded_and_separate_from_host_output`,
  `structured_logs_and_message_out` and the logger identity and lifetime
  tests.
