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
Server attributes hold booleans, numbers and strings.
The behavior below is measured (Studio play sessions, `studio-queue-2/local-services`, `server_attributes`), and server and client answer alike.

- `InitializeServerAttributesForStudio(attributes)` replaces the whole set and returns `true, nil`.
  An array or a non-table raises `Unable to cast Array to Dictionary` or the matching cast error, and a value of another type returns `false` with `Invalid type for server attribute: '<name>'`.
  Rook accepts the call although `IsStudio()` is false, since nothing else can initialize the set.
- `GetServerAttribute(name)` returns the value and `nil`, or `nil` and `Server attribute '<name>' not found`.
- `SetServerAttribute(name, value)` changes only an initialized name and keeps its type.
  An unknown name returns `false` with the not-found message, another type returns `false` with `Value for attribute '<name>' must be a <type>`, and `nil` raises `Argument 2 missing or nil`.
- Names and string values have no length limit.
  A table passed as a name reads as `{}`.
- The `string` and `boolean` forms of the type message are Inference; Studio printed the `number` form.

## Checks

2026-12-20, headless Rook, shared `engine/rook/target`:

- Before the binding, four new tests failed with
  `MatchmakingService:<method> is not implemented in Rook yet`.
- `cargo test --offline --locked -j 3 -p rook-lua-services --lib matchmaking`:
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
