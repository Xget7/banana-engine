# DataStore

Measured in Studio 0.751.0.7511598 in a private published place with API access, set `storage-published`, two Play sessions.
None of this is a result from a live Roblox server.

## Unpublished places

Studio refuses storage in an unpublished place, for example `You must publish this place to the web to access DataStore.` and `You must publish this place to use MemoryStoreService.`, measured in set `hosted`.
Rook has no unpublished state: it answers as a published place with API access does, from the session, and nothing is written outside the machine.
This difference is accepted.

## Returned values

A read or removal that finds nothing returns no values, not `nil nil`.
`IncrementAsync` on a standard or global store returns the value and a `DataStoreKeyInfo`.
`OrderedDataStore` calls return the value alone, and its `SetAsync` returns nothing.

## Names and page sizes

An empty store name raises `DataStore name can't be empty string`.
A scope over 50 characters raises `DataStore scope is too long`.
`ListKeysAsync`, `ListVersionsAsync` and `ListDataStoresAsync` take a negative page size.
Which size Studio uses for a negative page size is unmeasured, and Rook uses the default.

## Listings

`ListDataStoresAsync` lists standard stores only, so an ordered store is never listed.

`ListKeysAsync` pages follow the service's partitions, so a page may be empty or short while `IsFinished` is false.
Rook's pages are full and in key order.

## UpdateAsync

A callback that returns nil cancels the update, and `UpdateAsync` returns one nil.
A callback that errors makes `UpdateAsync` return nothing, without raising.
A callback that yields also makes `UpdateAsync` return nothing.
What Studio writes to the output for those two is unmeasured, and Rook logs the callback's error.

## Versions

A standard or global key keeps one version per UTC hour: a later write in the same hour replaces the latest one.
A removal keeps the version before it and adds a deleted one, which the next write of the same hour replaces.
The hourly rule is documented by Roblox, and Studio's rows agree with it within one hour.
A version that no longer exists reads as nothing, and removing it succeeds.
A version id of another shape raises `502: API Services rejected request with error. Error code: 25 Reason: The provided version is not valid.`
What Studio does across an hour boundary is unmeasured.

## Refusals

Errors carry the hosted service's code: `101` empty key name, `102` key name over 50 characters, `103` a value an ordered store does not take, `104` a value that is not data, `511` metadata over 300 bytes.
A value of metadata between 251 and 300 characters is unmeasured, and Rook still refuses it with `AttributeSizeTooLarge`.
`BatchGetAsync` on a store that is not ordered raises its error as a JSON object naming `BatchGetUnsupportedOperation`.
The error for an ordered value that is a fraction is unmeasured.

## From a client

`GetRequestBudgetForRequestType` and `SetRateLimitForRequestType` are accepted, and every other member is refused.
Whether a limit set by a client changes anything on the server is unmeasured, and in Rook it does not.
