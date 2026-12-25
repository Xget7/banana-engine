# DataStore

Measured in Studio 0.751.0.7511598 in a private published place with API access, set `storage-published`, two Play sessions.
None of this is a result from a live Roblox server.

## Returned values

A read or removal that finds nothing returns no values, not `nil nil`.
`IncrementAsync` on a standard or global store returns the value and a `DataStoreKeyInfo`.
`OrderedDataStore` calls return the value alone, and its `SetAsync` returns nothing.
