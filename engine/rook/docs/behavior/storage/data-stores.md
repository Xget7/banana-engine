# DataStore

Measured in Studio 0.751.0.7511598 in a private published place with API access, set `storage-published`, two Play sessions.
None of this is a result from a live Roblox server.

## Returned values

A read or removal that finds nothing returns no values, not `nil nil`.
`IncrementAsync` on a standard or global store returns the value and a `DataStoreKeyInfo`.
`OrderedDataStore` calls return the value alone, and its `SetAsync` returns nothing.

## Names and page sizes

An empty store name raises `DataStore name can't be empty string`.
A scope over 50 characters raises `DataStore scope is too long`.
`ListKeysAsync`, `ListVersionsAsync` and `ListDataStoresAsync` take a negative page size.
Which size Studio uses for a negative page size is unmeasured, and Rook uses the default.

## UpdateAsync

A callback that returns nil cancels the update, and `UpdateAsync` returns one nil.
A callback that errors makes `UpdateAsync` return nothing, without raising.
A callback that yields also makes `UpdateAsync` return nothing.
What Studio writes to the output for those two is unmeasured, and Rook logs the callback's error.
