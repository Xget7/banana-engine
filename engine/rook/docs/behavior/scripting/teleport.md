# Teleport settings and the teleport GUI

On 2026-12-20, Studio 0.751.0.7511598 ran local TeleportOptions probes
in Glasswake-API.
The TeleportService sections use the Creator Hub snapshot
and offline tests with reflection 0.744.0.7441077.

TeleportService is implemented in
`rook_lua::api::methods::teleport`, with TeleportOptions data.
Rook runs one
place per DataModel and has no teleport transport, so nothing here moves a
player between places or servers, and no call reports a completed transfer.

## Grounding

The snapshot is 2026-12-18T21:25:37Z.
The declarations come from
`engine-api/classes/TeleportService.md` (SHA-256 `a8d126cd...`):

| Member | Declaration |
| --- | --- |
| `GetTeleportSetting` | `GetTeleportSetting(setting: string): Variant`, Security None |
| `SetTeleportSetting` | `SetTeleportSetting(setting: string, value: Variant): ()`, Security None |
| `SetTeleportGui` | `SetTeleportGui(gui: Instance): ()`, Security None |
| `GetArrivingTeleportGui` | `GetArrivingTeleportGui(): Instance`, Security None |
| `CustomizedTeleportUI` | boolean, ReadWrite, deprecated, does nothing |

The pinned reflection has the same four methods and the property, with no
security level of their own.
The documented capabilities (Teleport, UI) are
sandbox capabilities Rook does not model separately.

## Local TeleportOptions data

Two Play sessions ran the same seven inputs in a Script and a LocalScript.
With index 1 present, the result kept the contiguous prefix.
A table with
indices 1 and 3 and a named field returned only index 1.
Without index 1,
numeric keys 0 and 2 became strings and the named field survived.
A boolean
dictionary key failed and the previous value remained readable.
A function
in a discarded named field did not prevent the array copy.

The original Rook copy preserved sparse numeric keys and accepted boolean
keys.
The local copy now applies the observed conversion recursively.
The harness keeps the fixtures and paired captures under
`out/relay-coverage/world-batches/teleport-shape` and `services-detail`.
Numeric and string keys that collide after conversion, exact error text
and cross-place transfer remain unverified.

## Teleport settings

`GetTeleportSetting(setting)` and `SetTeleportSetting(setting, value)` keep a
per-DataModel table of values under string keys, in the same Lua state as the
TeleportOptions data:

- A key nothing stored reads `nil`. `SetTeleportSetting` replaces an earlier
  value and refuses `nil` with `Argument 2 missing or nil` (measured, `studio-queue-2/local-services`).
- Values are copies.
  The setter copies what the script passed, so later
  changes to that table or buffer do not reach the stored value; the getter
  copies again, so changing a result reaches neither the stored value nor the
  next call.
- The allowed values are the ones local TeleportOptions keep: any value, Instances and functions included, with only the array part of a mixed table (measured).
  Cyclic tables are refused, and each copy allows 64 table levels, 65,536 entries
  and 1 MiB of buffer data (local policy, see
  [EditableImage limits](../meshes/editable-image.md) for how these limits are
  shared).
- `SetTeleportGui(nil)` clears the pending GUI (measured).
- The store belongs to one DataModel: a server and each client have their
  own, a setting in one is not visible in another, and no setting is
  invented when none was stored.

Creator Hub says settings are intended for the client and can only be
accessed there.
Rook answers on the server and the client, because the
reflection declares no restriction and Studio's server behavior has not been
measured; the server copy is local to that server and crosses no boundary.

Cross-place persistence is not supported: there is no teleport, so a value
set in one place cannot be read in another.

## Teleport GUI

`SetTeleportGui(gui)` accepts an Instance and keeps it as the loading GUI for
the next teleport of this DataModel, replacing the one set before.
It does
not reparent the GUI, and the entry is dropped when the instance is freed.
The argument is required: a missing argument or an explicit `nil` raises
`Argument 1 missing or nil`, and a non-Instance raises
`Unable to cast value to Object`.

`GetArrivingTeleportGui()` returns `nil` on the server and the client,
before and after `SetTeleportGui`.
A direct session arrives with no custom
loading screen, and setting an outgoing GUI does not make it an arriving one,
so no arrival is faked.
The same holds for `GetLocalPlayerTeleportData()`.

`CustomizedTeleportUI` is the deprecated property it always was: readable and
writable, with no effect.

## Remote teleport methods

`Teleport`, `TeleportAsync`, `TeleportToPlaceInstance`,
`TeleportToPrivateServer`, `TeleportToSpawnByName`, `TeleportPartyAsync`,
`ReserveServer`, `ReserveServerAsync`, `GetPlayerPlaceInstanceAsync` and
`PromptExperienceDetailsAsync` check their arguments with the texts Studio prints (measured, `studio-queue-9/reviews`, `service_refusals`), then raise
`TeleportService:<name> requires Roblox web services and is not available offline`.
A local call can't
start a transfer, and Rook does not return a success value, a reserved server
or a job id it cannot produce.

## Verification

Six regression tests in `rook-lua-characters/src/tests/scripting/teleport.rs` were added
to the five TeleportOptions tests: a settings round trip with the nil
default, overwrite and clear; copy isolation for input, getter and nested
buffer; refused values that keep the earlier setting; two independent
runtimes; the GUI lifecycle with `GetArrivingTeleportGui` staying nil; and
the remote methods that stay unavailable.

The shared checkout's test build was broken by other sessions' in-flight
edits (`content/preload.rs`, `content/provider.rs` and `tests/effects.rs`), so
the tests ran in a clean HEAD copy with only this ticket's files and their two
module registrations applied, sharing the target directory:
`cargo test -p rook-lua-characters --lib teleport --locked -j 3` is 11 passed, 0 failed
(153 filtered out). `rustfmt --edition 2024 --check` passes on both changed
files.

The offline settings and GUI tests did not measure Studio errors.
Text for invalid
settings and GUI arguments is Inference.
Whether Studio refuses a value at
set time or strips it during the teleport is unmeasured; Rook refuses it at
set time because no teleport follows.
The arriving GUI and any cross-place
setting need a teleport transport that Rook does not have.
