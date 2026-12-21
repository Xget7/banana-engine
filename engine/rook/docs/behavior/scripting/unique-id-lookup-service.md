# UniqueIdLookupService

## Game script access

On 2026-12-20, two Glasswake-API Play sessions in Studio 0.751.0.7511598
denied `GetOrCreateUniqueIdRemoteCommand` before argument validation.
Both server and client scripts received the same missing `RemoteCommand`
capability error for an omitted argument and a number.
The traces are in
Banana Harness under `out/relay-coverage/world-batches/local-denials`.

Rook has no authorized RemoteCommand execution context.
The handler in
`rook-lua/src/api/methods/unique_ids.rs` denies calls before reading the
target or assigning identifiers.
The offline regression tests in
`tests/scripting/unique_id_lookup.rs` also check preserved identifiers.

## Service identity

Creator-docs mark `UniqueIdLookupService` NotCreatable and Service.
Rook
creates it on request through `game:GetService("UniqueIdLookupService")`;
the class name and `IsA` checks match, `Instance.new` denies it, and its
`Parent` is locked to the DataModel.

The reflected siblings `GetOrCreateUniqueId` and
`GetInstanceByRfc4122String` require RobloxScript access.
Game scripts
cannot read the instance's `UniqueId` property.

## Unverified behavior

Authorized identifier generation, descendant ordering, string format,
signals and persistence require a supported execution context.
