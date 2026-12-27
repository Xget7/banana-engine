# Hosting: closing, saved data and limits

Not yet checked against Studio: written on 2026-12-22 from the local Creator Hub snapshot of 2026-12-18.
The tests qualify the engine, not Studio parity.
A server and its clients still share one process, so nothing here has crossed a network.

## Closing a server

`Session::close`, `ServerThread::close` and `ServerHost::begin_close` end a game.

1. Every `BindToClose` function starts at once, each with the `CloseReason` (Creator Hub).
2. Every player leaves: `PlayerRemoving` fires while the Player is still there, then the Player is removed.
3. The server keeps stepping until the bound functions finish, for at most 30 seconds (Creator Hub).
4. `ServiceProvider.Close` fires last, on the server and on each client whose game ends (Creator Hub).

- `Options::close_timeout` holds the 30 seconds.
  Simulated and real time both count, except in sessions that run in lockstep, where only simulated time does.
- Bound functions that never yield share those 30 seconds.
- Functions still running at the limit are counted in a warning (Inference: the text).
- `BindToClose` functions start before `PlayerRemoving` fires (Inference).
- A function bound after the close began never runs (Inference).
- Nobody can join a closing server.
- Dropping a server without closing it runs none of this.

`rook-server` closes with `DeveloperShutdown` after `--seconds`, or when its prompt ends.
Ctrl-C and SIGTERM still end the process at once, so no bound function runs.

## Saved data

`rook-server --data <folder>` (`Options::data_stores`) keeps DataStores, OrderedDataStores and the GlobalDataStore in a folder.
Without it they last for the run.

- Each store is one file of JSON lines, with every version, its metadata and its user ids.
- A save is in the file before `SetAsync` returns, so a killed server loses nothing it had saved.
- Saves are not forced to the disk, so a power cut can lose the last ones.
- A last record cut short is dropped with a warning.
  Damage anywhere else stops the server from starting and names the file and the line.
- One server at a time uses a folder.
  A second one refuses to start.
- A save that fails raises an error in the script and changes nothing.
- A file grows with each save and is rewritten at the first save after a start.

Measured on 2026-12-22 on an Apple silicon Mac: the budget is 2 s for 2,000 saves and 1 s for loading them.

## Leaving and coming back

A client that leaves takes its Player, character, replicator, TextSources, queued messages and waiting calls with it.
An `InvokeClient` waiting for that client raises an error.
Removing the TextSources is Inference.
The server keeps one small record for each departed connection until it closes.

A player who comes back gets a new Player and a new connection, and their saved data.

## Limits

| Limit | Value | Source | Where |
|---|---:|---|---|
| Script time without yielding | 10 s | Studio's default | `Options::script_timeout` |
| Luau heap of one DataModel | 1 GiB | Rook's choice | `Options::memory_limit` |
| Remote requests of each type from one client | 500 a second | Creator Hub, "about 500" | `NetworkLimits::requests_per_second` |
| UnreliableRemoteEvent payload | 1,000 bytes | Creator Hub | `NetworkLimits::unreliable_bytes` |
| RemoteEvent and RemoteFunction payload | 4 MiB | Inference, from the DataStore value limit of 4,194,304 | `NetworkLimits::message_bytes` |
| Waiting messages of one client | 2,048, or 16 MiB | Inference | `NetworkLimits::waiting_messages`, `waiting_bytes` |
| Remote data one DataModel sends in a frame | 64 MiB | Inference | `rook-lua/src/net.rs` |
| Output one DataModel writes between two reads of its log | 64 MiB | Inference | `rook-lua/src/runtime/world.rs` |
| Nesting of a remote's tables | 64 levels | Inference | `rook-lua/src/net.rs` |

- A script over its time or the heap gets the error at its next call or loop, and again after each `pcall` that catches it.
  The other scripts go on.
- A heap over the limit is collected before the error is raised.
- Requests over the rate wait and run later in their order (Creator Hub).
  Unreliable ones are dropped.
- Requests that find no room to wait are discarded, with one error until the queue has emptied.
- Events for a remote nobody listens to wait for a handler, in their order (Creator Hub).
- Messages over the rate and messages with no handler wait in the same room, so both count against one client's two waiting limits.

The tests set small values for the waiting, script time and heap limits, so they show that each limit is applied, not that its default is reached.
The client's own waiting room for server messages has no test, and nor does the `InvokeClient` side of the rate.

Not limited:

- Instances, and the memory they use outside Luau.
- The time all scripts take in one frame.
  A scheduled job has its own 10 seconds.
- One allocation, which can pass the heap limit by up to 1 GiB before it is noticed, on a server or a client.
  The heap test makes allocations smaller than its limit and does not bound this overshoot.
- Messages that are not remote calls: poses, Tool moves, drags and seats.

## Messages from a hostile client

`ServerHost::deliver` checks each message before any script or the world sees it.

- A message naming an instance its client can't see, or one of the wrong class, does nothing.
- An instance its client can't see arrives as nil in a remote's arguments.
- Every `InvokeServer` gets one answer, an error when the remote is not there.
- A reply to a question the server did not ask that client does nothing.
- Positions, rotations and velocities that are not finite are refused.
- Nothing from a client that has left has an effect.

A decoder for a network does not exist, so malformed bytes are untested.
One has to limit nesting itself, before it builds a message.

## Sessions in one process

Two sessions share no instance, DataStore, MemoryStore, SharedTable, `_G`, signal, tag, attribute, message topic or log.
They can share one read-only content resolver.
The isolation test gives each session its own, so what one session can tell from another's loads through a shared resolver is not tested.
The test steps two sessions in turn on one thread; `rook-engine/tests/leftovers.rs` covers servers on their own threads, without clients.

## Fixed scenes

`tests/hosting/scale.rs` builds 200 and 2,000 parts on a floor, one in ten unanchored, with one client.
Measured on 2026-12-24 on Linux with a Ryzen 5 2600, natively, in the dev profile (optimized):

| Measurement | 200 parts | 2,000 parts | Budget |
|---|---:|---:|---:|
| Build and load | 58 ms | 113 ms | 5 s |
| A client joins | 15 ms | 33 ms | 2 s |
| Session step, p50 of 240 | 0.53 ms | 0.79 ms | 20 ms |
| Session step, p95 of 240 | 1.4 ms | 4.0 ms | 50 ms |
| An attribute on every part reaches the client | 2.3 ms, 1 frame | 12 ms, 1 frame | 500 ms, 2 frames |
| Server Luau heap | 341 KB | 726 KB | 2,048 KB |

The budgets are far above the measurements because tests share their machine, so they catch gross regressions only.
Process memory, the renderer and a network are not measured.

## Tests

| What | Tests | Failing control |
|---|---|---|
| Closing | `rook-engine` `tests/hosting/shutdown.rs` | `the_order_check_fails_on_players_who_left_first_and_on_a_plain_drop` |
| Saved data | `tests/hosting/saving.rs` | `the_restart_check_fails_for_a_server_that_was_dropped_or_kept_nothing` |
| The server process | `rook-server` `tests/hosting.rs` | Red before the close and the folder existed |
| Hostile messages | `tests/hosting/hostile.rs` | `the_same_messages_on_what_a_client_may_use_do_have_effects` |
| Limits | `tests/hosting/bounds.rs`, `tests/hosting/waiting.rs` | `the_limits_follow_the_options` |
| Fixed scenes | `tests/hosting/scale.rs` | `the_frame_budget_fails_a_server_that_wastes_every_frame` |
| Sessions apart | `tests/hosting/isolation.rs` | The session that writes must see all of it, its marker in both logs |
| Leftovers | `rook-engine/tests/leftovers.rs` | The counts must rise while clients are there |
