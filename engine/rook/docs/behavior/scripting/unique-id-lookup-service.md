# UniqueIdLookupService

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-19 (reflection 0.744.0.7441077); automated tests are offline.

## Identity and access

Creator-docs mark `UniqueIdLookupService` NotCreatable and Service.
Rook
creates it on request through `game:GetService("UniqueIdLookupService")`;
the class name and `IsA` checks match, `Instance.new` denies it, and its
`Parent` is locked to the DataModel.

The service exposes one game-script method, `GetOrCreateUniqueIdRemoteCommand`,
with security None.
The reflected siblings `GetOrCreateUniqueId` and
`GetInstanceByRfc4122String` remain RobloxScript-only and raise the standard
`lacking capability RobloxScript` error for game scripts.
The `UniqueId`
property on instances also stays hidden from game scripts (its read security
is RobloxScript), while the service method is the supported way to read or
create one.

## GetOrCreateUniqueIdRemoteCommand

`GetOrCreateUniqueIdRemoteCommand(instance)` takes a required Instance:

- A missing or nil argument raises `Argument 1 missing or nil`; a non-Instance
  argument raises `Unable to cast value to Object`.
- It returns a string: the 32-digit lowercase hexadecimal form produced by
  `rbx_types::UniqueId`'s display (`random`, then `time`, then `index`).
- If the instance already has a non-nil UniqueId, that id is returned without
  changing anything.
  If it is missing or nil, a new UniqueId is generated for
  the instance and for every descendant that lacks one; descendants that
  already have an id keep it.
- Repeated calls return the same string.
  Newly generated ids are stored on
  each instance's UniqueId property without journaling or signals, like ids
  loaded from a place.

The implementation is in `rook_lua::api::methods::unique_ids`.
Each DataModel
has its own DOM, so server and client UniqueIds are isolated; the method is
reachable on both sides because its security is None.

## Limits and inference

Creator-docs call the result an RFC-4122 string; Rook returns the 32
lowercase hex digits that `rbx_types::UniqueId` parses and displays for
Roblox files.
If Studio's remote command hyphenates the canonical UUID form,
that difference is unmeasured.
Generation depends on the system clock being
after the 2021 UniqueId epoch; failure raises `Unable to generate UniqueId`.
Whether Studio generates ids in a specific descendant order, surfaces a
signal for generated ids, or persists them to a saved place is not measured
in Studio (Rook writes the stored property without a journal entry, and the
place serializer already handles UniqueId values).
WASM builds were not
tested for this slice.
