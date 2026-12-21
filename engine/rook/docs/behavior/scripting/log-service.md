# LogService

On 2026-12-20, two Studio 0.751.0.7511598 Play sessions in Glasswake-API
measured structured errors and events in ordinary server and client scripts.
Banana Harness stores the fixtures and raw traces under
`out/relay-coverage/world-batches/log-events` and `local-denials`.
Other behavior below uses the Creator Hub snapshot and native tests.

The history lives in `crates/rook-lua/src/runtime/world.rs` and the service's
Luau in `crates/rook-lua/src/api/luau/logging.luau`.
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
- A structured entry also has `context`, a dictionary of primitive values,
  and `logger`, the full path of the logger that emitted it.
- `print`, warnings, child logger errors, `Info`, `Output` and `Warn` are recorded.
  The history belongs to one DataModel and survives the host draining its
  output queue.
- The returned tables are copies: changing a row or a `context` value does
  not change the history, and the next call builds new rows and copies each
  context again.

## Clearing

`LogService:ClearOutput()` empties the history, so later calls return only
entries logged after it (Confirmed: Creator Hub).
A result already returned, or a snapshot a pending `GetLogHistoryAsync`
holds, keeps its entries.

## Structured logging and MessageOut

`Info`, `Warn`, `Error`, `Output` and `Log` take an optional context table
whose string and numeric keys fill `{key}` placeholders in the message
(`{{` and `}}` are literal braces).
Values are stored as primitives: numbers, strings and booleans as they are,
instances as their full name, logger instances as their full path and
functions as `<function>`.
Other values are stored as `tostring` gives them.

The service and child logger differ for `Error` and `Log(MessageError, ...)`.

| Receiver | Result under pcall | History | MessageOut |
| --- | --- | --- | --- |
| LogService | Raises a table | No entry | No event |
| Child logger | Returns nil | One entry | Child, parent logger and service |

The two `Info` controls returned normally and each produced a history
entry and a service event.
The child control also reached the parent and
child listeners.
Rook keeps a separate host diagnostic for a caught
service error.
The Studio probes only measured script-visible behavior.
Uncaught errors were outside the fixture.

## GetLogHistoryAsync

The Creator Hub declares `LogService:GetLogHistoryAsync(user: User): Array`.
Reflection lists `user` as `d:User`, returns `g:Array`, tags it `Yields` and
gives it no security level.
The page says it returns the log history of a Team Test participant's client
or of the Team Test server, at most the 512 most recent entries, in the same
format as `GetLogHistory`, and that it is only available from a
participant's client during a Team Test.
`User.fromId(0)` asks for the server's history.

Rook has no Team Test and no `User` datatype, so it implements the one
participant a DataModel holds (Approximation):

- The argument is a `Player` (its `UserId`) or a number user id, where 0 is
  the server.
  Any other value raises `Expected User`; a missing or nil argument raises
  `Argument 1 missing or nil`.
- Rook requires a client and a matching local participant ID.
  Otherwise it raises `RemoteLogsUnavailable`.
- The call takes the snapshot at once, yields for one Task step (as
  `task.wait()` does) and then returns it (Inference: the yield is documented,
  its length is not).
  Entries logged or cleared while it waits do not change the result.
- The entries are `GetLogHistory`'s, in the same order and format, including
  `context` and `logger` (Confirmed: Creator Hub says the same format).

Studio returned `RemoteLogsUnavailable` for the numeric control 123 and
`Argument 1 missing or nil` for omitted and nil inputs in the local world.

## Not implemented

- Another Team Test participant's history, including the server's from a
  client: Rook runs one DataModel per runtime and has no channel to another
  one's history.
- The `User` datatype: `Player.User` reads nil, so the Creator Hub example's
  `player.User` argument fails the nil check.
- Whether Studio yields before or after it checks access, and its exact
  errors.

## Tests

In `rook-lua`'s `tests::scripting::logging`:

- `get_log_history_async_snapshots_in_order_then_resumes`
- `get_log_history_async_keeps_its_snapshot_across_clear`
- `get_log_history_async_checks_arguments_and_side`
- `get_log_history_async_is_client_only`
- `log_history_is_bounded_and_separate_from_host_output`,
  `structured_logs_and_message_out` and the logger identity and lifetime
  tests.
