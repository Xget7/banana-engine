# MatchmakingService

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-20 (reflection 0.744.0.7441077); automated tests are offline.

## Identity and access

Creator Hub declares `MatchmakingService` NotCreatable, Service and
NotReplicated under Instance, "responsible for managing custom matchmaking
data" (`engine-api/classes/MatchmakingService.md`, snapshot
2026-12-18T21:25:37Z, SHA-256 `9fc31bb2...`).
`GetServerAttribute(name: string): Tuple`,
`SetServerAttribute(name: string, value: Variant): Tuple` and
`InitializeServerAttributesForStudio(serverAttributes: Dictionary): Tuple`
all have Security None, Thread Safety Unsafe and Capabilities Basic.
Rook creates the service on request from the pinned reflection.
`RunService:IsStudio()` is false in Rook.

## Server attributes

The [matchmaking guide](https://create.roblox.com/docs/en-us/matchmaking/attributes-and-signals)
says server attributes are not persistent, last only as long as the server is
active, and are managed through this API.
Rook keeps them in the Lua state's registry for the session.
Two runtimes, and a server and its client, never share them, and no Roblox
matchmaking service is contacted.
Values use the same types as Instance attributes: booleans, numbers, strings,
Vector3 and the datatypes attributes accept, including Enum items.
`nil` removes a name.
Getters build a fresh Lua value from the stored copy, so a returned datatype
never aliases the store.

## GetServerAttribute

- `name` is a string.
  The page limits it to 50 characters; a longer name returns `nil` and a
  message.
- A set name returns its value and `nil`.
- An unset name returns `nil` and a message.
  The exact text is Rook's own, because the page does not print it.

## SetServerAttribute

- `name` is a string, limited to 50 characters as above.
  A longer name returns `false` and a message.
- `value` is a Variant.
  The page also says "maximum of 50 characters" for it, which has no clear
  meaning for a Variant, so Rook applies the limit to string values only and
  leaves the other types unmeasured.
- An unsupported attribute type returns `false` and the attribute error.
- A stored value returns `true`.
  `nil` removes the name, as it does for Instance attributes (Inference).

## InitializeServerAttributesForStudio

The page says the method is optional and has no effect outside Studio.
Rook is not Studio, so it changes nothing and returns `false` with
`InitializeServerAttributesForStudio is only available in Studio.`
The page does not say what the call returns outside Studio, so the message
is Rook's (Inference).
A valid dictionary still validates first: the argument must be a table,
names must be strings of at most 50 characters, and values must be supported
attribute types.
Because no schema is ever installed, `SetServerAttribute` accepts any valid
name.

## Client calls

Rook denies the three methods on a client with
`InvalidClientAccess: MatchmakingService must be called from server.`
This is Inference: the page states no client restriction, but server
attributes belong to the server and the class is NotReplicated.
The other web-backed services in Rook are server-only as well.

## Checks

2026-12-20, headless Rook, shared `engine/rook/target`:

- Before the binding, four new tests failed with
  `MatchmakingService:<method> is not implemented in Rook yet`.
- `cargo test --offline --locked -j 3 -p rook-lua --lib matchmaking`:
  4 passed, 0 failed.
- The full `cargo test --offline --locked -j 3 -p rook-lua --lib`:
  743 passed, 0 failed.
- `rustfmt --edition 2024 --check` passed on the new file and `web.rs`.
- Clippy reports nothing in the new files; its remaining warnings are in
  `core/functional_test.rs` and `tests/scripting/user_settings.rs`.

The tests cover a value round trip for string, number, boolean, Vector3 and
Enum item, overwrite, removal, unknown names, session isolation, client
denial, and invalid input for each member.

## Limits

- No Studio comparison, so every error text, the client denial and the
  no-op return are Inference.
- The 50-character limit's unit for non-string values, Dictionary value
  support beyond attribute types, and schema behavior in Studio are
  unmeasured.
- No method yields, so cancellation does not apply.
- Nothing here performs or observes a hosted matchmaking effect.
