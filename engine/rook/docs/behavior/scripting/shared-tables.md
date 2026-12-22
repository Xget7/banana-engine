# Shared tables

Checked against Studio 0.751 on 2026-12-22, in two Play sessions, server and client.
Only what Handles and Printing call measured was checked.
The rest was written from the local Creator Hub snapshot on 2026-12-19 (reflection 0.744.0.7441077); automated tests are offline.

`SharedTableRegistry` and the `SharedTable` datatype are implemented in
`rook_lua::api::methods::shared_tables` and `rook_lua::types::shared_table`.
The pinned reflection exposes both registry functions and no property or
member with a security exception: both are reachable by game scripts on the
server and client.

## Registry

`SharedTableRegistry:GetSharedTable(name)` returns the SharedTable registered
under `name`.
When the name is absent it creates an empty table, registers it
and returns it.
Calling it again returns another [handle](#handles) of the same table, and every script in the DataModel sees the same entries.

`SharedTableRegistry:SetSharedTable(name, st)` registers `st` under `name`,
replacing any prior table there.
Passing `nil` (or omitting `st`) unregisters
the name without changing tables scripts already hold.
Both methods return no
values.

The registry is stored per Lua state, so server and client DataModels stay
isolated.
Creator-docs describe sharing across scripts in the same data model;
Rook never shares a table between its server and client runtimes.
Missing
names raise `Argument 1 missing or nil`, names of another kind are [read as text](argument-casts.md#conversions), and a non-SharedTable value in `SetSharedTable`
raises `Unable to cast double to SharedTable`.

## Keys and values

Keys are strings (arbitrary bytes preserved) or nonnegative integer numbers
below 2^32 (`0` through `4294967295`).
Negative, fractional, NaN, infinite,
overflowing, boolean, table and nil keys raise an error.

Values are booleans, numbers, strings, Vector3s (Lua vectors), Vector2 and the
serializable datatypes Rook represents (`CFrame`, `Color3`, `BrickColor`,
`UDim`, `UDim2`, `NumberRange`, `NumberSequence`, `ColorSequence`, `Font`,
`Content`, numeric vectors, `Ray`, `Rect`, `Region3`, `Region3int16`, `Faces`,
`Axes`, `PhysicalProperties` and `EnumItem`), or other SharedTables.
Functions,
threads, tables and Instances raise an error. `SharedTable.new(table)`
converts nested Lua tables into new SharedTables once per table, preserving
cycles.

Reading a missing key returns `nil`.
Assigning `nil` removes the key.
`SharedTable.size` counts entries and `SharedTable.isFrozen` reports the
read-only flag.

## Operations

- `SharedTable.clone(st, deep?)` returns an unfrozen clone.
  A shallow clone
  shares nested SharedTables by reference; a deep clone copies each reachable
  SharedTable once, including cycles.
- `SharedTable.cloneAndFreeze(st, deep?)` clones as above and freezes the
  result (and every cloned nested table in a deep clone).
  Frozen tables allow
  reads, iteration and size queries; assignment, `clear`, `increment` and
  `update` raise `Attempt to modify a frozen SharedTable`.
- `SharedTable.clear(st)` removes every entry.
- `SharedTable.increment(st, key, delta)` requires an existing numeric entry,
  adds `delta`, and returns the previous value.
- `SharedTable.update(st, key, f)` calls `f` with the current value (or `nil`
  for a missing key).
  A non-`nil` result is stored; a `nil` result removes the
  entry.
  If the callback modifies the table before returning, Rook retries
  with the new value up to 32 attempts, then raises
  `SharedTable update did not settle`.
  Errors raised by `f` propagate.
- Iteration (`for k, v in st do`) walks a snapshot of the entries in Rook's
  sorted order (number keys ascending, then string keys by byte order) and
  does not observe writes made during that loop.

## Handles

Every read of a table from the registry or from another SharedTable gives a new handle.
Two handles of one table are `==`, but `rawequal` is false.
Measured in Studio 0.751 on 2026-12-22, on server and client.

## Printing

`tostring(st)` gives `SharedTable: 0x` and 16 lowercase hex digits.
The digits belong to the handle: one handle prints the same text every time, also after a write, and two handles of one table print different ones.
Measured in Studio 0.751 on 2026-12-22, with other digits in each session.
Rook makes the digits from a count of handles and a key drawn once per process, so they hold no address and differ from run to run.

## Limits and inference

These details are not fixed by the local Creator Hub text and remain
`Inference` until measured in Studio: error wording, `update` accepting a missing key and treating a
returned `nil` as removal, and the sorted snapshot iteration order.
Rook runs
one Luau VM per DataModel and has no parallel Actor execution yet, so atomic
operations are atomic within that serial VM, not across OS threads.
Cyclic
SharedTable graphs are held by reference counts and are reclaimed with the
process rather than when the last script handle is dropped.
