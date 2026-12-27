# Chat service API

Checked against Studio 0.751 on 2026-12-22.
The comparison is Play on build 0.751.0.7511598, server and client: the 27 rows a side of harness `out/relay-coverage/member-rows`, probe `chat_members`.
The Creator Hub reference was read on 2026-12-18 (snapshot `2026-12-18T21:25:37Z`).

[Chat](https://create.roblox.com/docs/en-us/reference/engine/classes/Chat) is a
`NotCreatable`, `Service`, `NotReplicated` class under `Instance` that houses the
legacy Luau chat system.
The legacy chat itself, TextChatService and Roblox's
chat window are covered by [Chat](chat.md).
This page covers the scriptable
members of the Chat service.

Code: `rook-lua`'s `api/methods/chat.rs`, with tests in
`rook-lua/src/tests/chat.rs`.

## Chat:Chat

`Chat:Chat(partOrCharacter: Instance, message: string, color?: ChatColor)`
fires `Chat.Chatted(part, message, color)` with the values it was given.
`color` defaults to `Enum.ChatColor.Blue`.
It returns no values.

- `partOrCharacter` must be an Instance and `message` casts to a string.
- `color` accepts a `ChatColor` EnumItem, its number or its name; another enum
  item or an unknown number is `Unable to cast Material to ChatColor` or
  `Unable to cast double to ChatColor`.
- A bad argument raises before the event fires.
- The event fires on every connection in the calling Lua state.
  Connections
  are independent, and a disconnected one stops receiving.
- Creator Hub says a server's `Chatted` replicates to connected clients.
  Rook
  has no transport for that event, so only the peer that calls `Chat` sees it.
- Roblox's `BubbleChat` LocalScript draws the bubble; Rook does not draw one.

## Chat:RegisterChatCallback and Chat:InvokeChatCallback

`RegisterChatCallback(callbackType: ChatCallbackType, callbackFunction:
Function)` keeps the function for later invocation.
Registering the same type
again replaces the earlier function.
It returns nothing.

`InvokeChatCallback(callbackType: ChatCallbackType, ...)` calls the registered
function with the remaining arguments and returns its results.
With nothing
registered it returns no values (measured).

The callback types have a documented side:

| ChatCallbackType | Side |
| --- | --- |
| `OnCreatingChatWindow` | client |
| `OnClientSendingMessage` | client (not invoked by the chat system) |
| `OnClientFormattingMessage` | client |
| `OnServerReceivingMessage` | server |

Registering a client callback on a server raises
`Chat client callbacks can only be set from a local script.` (measured).
Registering the server callback on a client
raises `Chat:RegisterChatCallback: <name> can only be registered on the
server` (Inference).
Rook does not invoke callbacks on its own; the legacy chat system or a
script calls `InvokeChatCallback`.

Callbacks are kept in the Lua state's registry, so a server and a client, or
two runtimes, never share them.

## Chat:SetBubbleChatSettings

`SetBubbleChatSettings(settings: Variant)` is client-only.
A missing argument is `Argument 1 missing or nil` on both sides; otherwise a server raises
`SetBubbleChatSettings can only be called from the client` (measured).
A client accepts any value, a string or a table with an unknown key included (measured).
Rook keeps a
copy of a table per Lua state and ignores other values.

No bubble renderer reads the stored settings yet, so the call has no visible
effect.
The table is copied one level deep: changing a nested table after the
call can still change the stored value.

## Chat:FilterStringForPlayerAsync

`FilterStringForPlayerAsync(text: string, player: Player): string` is
deprecated in favour of `FilterStringAsync` and `FilterStringForBroadcast`.
It
works only on the server; on a client it raises
`Chat:FilterStringForPlayerAsync can only be called on the server` (Inference).
An Instance that is not a Player raises `Argument 2 is invalid: expected 'Player' instance type` first, on both sides (measured).

Text filtering is a Roblox service with no public API.
When no `textfilter`
endpoint is configured the text comes back unchanged, as `FilterStringAsync`
does: a local session has no one to filter for.
Rook does not moderate text.
With an endpoint, Rook sends the same request shape as the other Chat filters
and returns its `chat` answer.

## Other Chat members

`CanUserChatAsync` and `CanUsersChatAsync` are true for players of the server, who may all chat with each other, and raise for [a user who is not in it](../scripting/platform-services.md#users-who-must-be-in-the-server). `FilterStringAsync` and `FilterStringForBroadcast` share
the local pass-through above.
See [Chat](chat.md) for the chat system.

## Tests

Nine regression tests in `crates/rook-lua/src/tests/chat.rs` cover the event
arguments, the default color, connection isolation and disconnect, argument
errors that do not fire, callback round trips, replacement, multiple arguments
and returns, missing callbacks, both sides' registration rules, per-runtime
isolation, bubble settings on both sides and bad input, and the server-only
deprecated filter.

Focused run, sharing the integration target directory:

```sh
CARGO_TARGET_DIR=out/integration-only CARGO_BUILD_BUILD_DIR=out/integration-only/build \
CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=3 \
cargo test --locked -p rook-lua --lib chat -j 3
```

Result: 9 passed, 0 failed.

## Limits

A valid `FilterStringForPlayerAsync` call and the server callback registered on a client were not measured in Studio.
Bubble chat drawing, callback invocation by the chat system, and server to
client replication of `Chatted` are not implemented.
The shared checkout had other sessions' in-flight compile errors, so the tests
ran in a clean `HEAD` copy with only this work applied, sharing the target
directory.
