# Chat service API

Creator Hub reference checked 2026-12-18 (snapshot `2026-12-18T21:25:37Z`).
Studio comparison is pending.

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
registered it raises
`Chat:InvokeChatCallback: no callback is registered for <name>`.

The callback types have a documented side:

| ChatCallbackType | Side |
| --- | --- |
| `OnCreatingChatWindow` | client |
| `OnClientSendingMessage` | client (not invoked by the chat system) |
| `OnClientFormattingMessage` | client |
| `OnServerReceivingMessage` | server |

Registering a client callback on a server, or the server callback on a client,
raises `Chat:RegisterChatCallback: <name> can only be registered on the
<side>`. Rook does not invoke callbacks on its own; the legacy chat system or a
script calls `InvokeChatCallback`.

Callbacks are kept in the Lua state's registry, so a server and a client, or
two runtimes, never share them.

## Chat:SetBubbleChatSettings

`SetBubbleChatSettings(settings: Variant)` is client-only.
On a server it raises
`Chat:SetBubbleChatSettings can only be called on the client`.
The settings
must be a table; anything else raises the usual argument error.
Rook keeps a
copy of the table per Lua state.

No bubble renderer reads the stored settings yet, so the call has no visible
effect.
The table is copied one level deep: changing a nested table after the
call can still change the stored value.

## Chat:FilterStringForPlayerAsync

`FilterStringForPlayerAsync(text: string, player: Player): string` is
deprecated in favour of `FilterStringAsync` and `FilterStringForBroadcast`.
It
works only on the server; on a client it raises
`Chat:FilterStringForPlayerAsync can only be called on the server`.

Text filtering is a Roblox service with no public API.
When no `textfilter`
endpoint is configured the text comes back unchanged, as `FilterStringAsync`
does: a local session has no one to filter for.
Rook does not moderate text.
With an endpoint, Rook sends the same request shape as the other Chat filters
and returns its `chat` answer.

## Other Chat members

`CanUserChatAsync` and `CanUsersChatAsync` are true in a local server: everyone
may chat with everyone. `FilterStringAsync` and `FilterStringForBroadcast` share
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

No Studio comparison was made, so the exact error wording for the callback,
bubble and filter paths is Inference except where Creator Hub states it.
Bubble chat drawing, callback invocation by the chat system, and server to
client replication of `Chatted` are not implemented.
The shared checkout had other sessions' in-flight compile errors, so the tests
ran in a clean `HEAD` copy with only this work applied, sharing the target
directory.
