# MemoryStoreDistributedCounter

Not yet checked against Studio: written from the local Creator Hub snapshot
(updated 2026-12-18) and reflection 0.744.0.7441077; automated tests are
offline.

## Sources

The Creator Hub snapshot has no page for `MemoryStoreDistributedCounter` and
the `MemoryStoreService` class page lists only `GetHashMap`, `GetQueue` and
`GetSortedMap`, so grounding the counter members by name reports them as
unresolved.
The only Creator Hub mention is the release note "Adds the
`MemoryStoreDistributedCounter` data structure to the `MemoryStoreService`
with support for `GetAsync()` and `IncrementAsync()` methods"
([release notes 733](https://create.roblox.com/docs/en-us/release-notes/release-notes-733),
also listed as pending).
The pinned reflection declares the members:

- `MemoryStoreService:GetDistributedCounter(name: string): MemoryStoreDistributedCounter`
  with no `Yields` tag.
- `MemoryStoreDistributedCounter:GetAsync(): int64`, tagged `Yields`.
- `MemoryStoreDistributedCounter:IncrementAsync(delta: int64, expiration: int64): int64`,
  tagged `Yields`.

Neither the release note nor the reflection documents a starting value, the
meaning of `expiration`, overflow, or the error text, so the points marked
Inference below are local choices.

## Offline behavior

The simulation lives in
`crates/rook-lua/src/api/methods/web/memory_stores.rs` beside the other
MemoryStore structures.
Each DataModel keeps one counter per store name in its Lua state, so two
scripts in the same session share it and a second session starts empty.
Nothing reaches Roblox's cloud, and no value survives the session.

`GetDistributedCounter` returns one stable `MemoryStoreDistributedCounter`
instance per name for as long as the instance is alive, like the other
MemoryStore getters.
An empty name raises `InvalidRequest`, and a missing name raises
`Argument 1 missing or nil`.

The methods are server only.
On a client the getter and both methods raise
`InvalidClientAccess: MemoryStoreService must be called from server.`

`GetAsync` returns the current value, which is 0 for a counter that was never
incremented or has expired (Inference: a counter is a number, so an absent one
reads as zero).
It does not refresh the expiration.

`IncrementAsync(delta, expiration)` adds `delta` atomically and returns the
new value.
The first increment starts from 0.
The expiration is 1 to 3,888,000 seconds, the same range as the other
MemoryStore items, and each increment sets the expiry to `expiration` seconds
after that call (Inference: the parameter is the item lifetime and the only
write refreshes it).
Once the scheduler clock reaches the expiry, the counter reads 0 again and
the next increment starts from 0.
A non-numeric `delta` raises `Unable to cast ... to int64`, and an out of
range expiration raises `InvalidExpirationTime`.
A result outside the signed 64-bit range raises
`InvalidRequest: Increment overflow.` and leaves the stored value unchanged.

## Limits

`delta` and `expiration` go through the shared MemoryStore integer argument
rule, which truncates a fractional number toward zero.
The exact Roblox behavior for fractional values, overflow and the initial
value is unmeasured, as is the error wording.
There is no quota, throttling or cross-server replication.
