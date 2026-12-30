# Chat window configuration

Creator Hub reference checked 2026-12-18 (snapshot `2026-12-18T21:25:37Z`).
Studio comparison is pending.

[ChatWindowConfiguration](https://create.roblox.com/docs/en-us/reference/engine/classes/ChatWindowConfiguration)
is a `NotCreatable` class under `TextChatConfigurations` that configures the default text chat window.
It has one method,
`DeriveNewMessageProperties(): ChatWindowMessageProperties`, with Security None, thread safety Unsafe and the Chat capability.
The properties are covered with [Chat](chat.md); this page covers the method and the object it makes.

Code: `rook-lua`'s `api/methods/gui/chat_window.rs`, wired in `api/methods/gui.rs`.

## ChatWindowConfiguration:DeriveNewMessageProperties

- Every call makes a new `ChatWindowMessageProperties` named after its class.
  It is a `TextChatMessageProperties` and an `Instance`, and it has no parent (Inference).
- It copies the window's current `FontFace`, `TextColor3`, `TextSize`, `TextStrokeColor3` and `TextStrokeTransparency`.
- `ChatWindowMessageProperties` is `NotCreatable`:
  `Instance.new("ChatWindowMessageProperties")` raises
  `Unable to create an Instance of type "ChatWindowMessageProperties"`,
  so this method is the only way to get one.
- `PrefixTextProperties` stays nil, and the inherited `PrefixText`, `Text` and `Translation` stay empty strings.
  Whether Roblox also derives a prefix object is Inference; nothing in the documentation says it does.
- The values are copied, not shared.
  Changing the window after a call does not change what was derived, and changing one derived object changes neither the window nor another derived object.
- Extra arguments are ignored.
- The call works the same on a server and a client.

## Defaults

A derived object from a fresh window reads:

| Property | Type | Rook value | Creator Hub |
| --- | --- | --- | --- |
| `FontFace` | `Font` | GothamSSm Medium | BuilderSansMedium |
| `TextColor3` | `Color3` | white | white |
| `TextSize` | int | 14 | not stated |
| `TextStrokeColor3` | `Color3` | black | black |
| `TextStrokeTransparency` | double | 0.5 | 0.5 |
| `PrefixTextProperties` | `ChatWindowMessageProperties` | nil | not stated |

The `FontFace` row is an open exception: the pinned reflection database gives the class default GothamSSm Medium, while Creator Hub documents `Font.BuilderSansMedium`.
The default lives in `rook-dom`, not in this method, and no Studio measurement exists to settle it, so it is recorded and not changed.

## Access

`AbsolutePosition` and `AbsoluteSize` read as `(0, 0)` in a headless runtime, but writing either from a game script raises
`Unable to assign property AbsolutePosition. Property is read only`
(or `AbsoluteSize`).
Creator Hub lists both as ReadWrite with Security None, while the pinned reflection marks the separate `AbsolutePositionWrite` and `AbsoluteSizeWrite` properties RobloxScriptSecurity.
The game-script denial is measured; a RobloxScript or CoreScript write is not.

## Errors

| Call | Result |
| --- | --- |
| `config.DeriveNewMessageProperties(workspace)` | `Expected ':' not '.' calling member function DeriveNewMessageProperties` |
| `workspace:DeriveNewMessageProperties()` | `DeriveNewMessageProperties is not a valid member of Workspace "Workspace"` |
| `TextChatService:DeriveNewMessageProperties()` | `DeriveNewMessageProperties is not a valid member of TextChatService "TextChatService"` |
| the method on a destroyed derived object | `DeriveNewMessageProperties is not a valid member of ChatWindowMessageProperties "ChatWindowMessageProperties"` |

## Evidence

**20 December 2026, BE-155, headless Rook, shared target `engine/rook/target`.**
Creator Hub's page (SHA-256 `81236372...`) declares the method as above and `ChatWindowMessageProperties` as `NotCreatable` with `FontFace`, `PrefixTextProperties`, `TextColor3`, `TextSize`, `TextStrokeColor3` and `TextStrokeTransparency` (SHA-256 `ea98a6a2...`).
Pinned reflection is Roblox 0.744.0.7441077.

Before the change, `out/engine-api.json` routed `Method DeriveNewMessageProperties` as `unimplemented`.
A measured red run of the first regression test failed with
`ChatWindowConfiguration:DeriveNewMessageProperties is not implemented in Rook yet`.

After the change:

- `cargo test --offline --locked -p rook-lua-interface --lib gui::chat_window -j 3` is 5 passed, 0 failed.
  They cover the copied appearance on a server, copied defaults, separation between the window and two derived objects, a client, and the self check, non-member, `NotCreatable`, read-only and extra-argument outcomes.
- `cargo test --offline --locked -p rook-lua-interface --lib gui:: -j 3` is 8 passed, 0 failed.
- `cargo test --offline --locked -p rook-lua --lib -j 3` is 686 passed, 0 failed.
- `cargo clippy --offline --locked -p rook-lua --lib -j 3 -- -D warnings` passed.
- `cargo fmt --check` passed on the changed files.

## Limits

No Studio run, so every default, the exact error wording, whether extra arguments are ignored and whether a prefix object is derived are unmeasured in Studio.
The Chat capability is not enforced separately: Rook models sandbox capabilities only for script identity, and a game script reaches the member as documented.
The chat window itself is not drawn, so nothing observes how a returned object styles a message.

Files: `engine/rook/crates/rook-lua-interface/src/api/methods/gui/chat_window.rs`, `engine/rook/crates/rook-lua-interface/src/api/methods/gui.rs`, `engine/rook/docs/behavior/gui/chat-window.md` and `engine/rook/docs/README.md`.

Other sessions' concurrent edits in the shared checkout were left intact and no commit was made.
