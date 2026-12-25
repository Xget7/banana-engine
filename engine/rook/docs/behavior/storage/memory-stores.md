# MemoryStore

Measured in Studio 0.751.0.7511598 in a private published place with API access, set `storage-published`, two Play sessions.
None of this is a result from a live Roblox server.

## Returned values

A hash map read that finds nothing, a cancelled hash map update and a queue read that finds nothing return no values.
A sorted map read that finds nothing returns `nil nil`.
A queue read identifier is 32 lower case hex digits.
Rook derives it from the count of reads in the run.

## Names and limits

An empty hash map, sorted map or queue name is accepted.
A negative queue invisibility timeout is accepted.
An expiration of 0 is accepted, and the refusal of an expiration out of range says it must be between 0 and 3,888,000.
What a read after a write with expiration 0 returns is unmeasured, and Rook drops the item.

## UpdateAsync

A callback that returns nil cancels the update: a hash map returns nothing, and a sorted map returns `nil nil`.
A callback that errors raises `TransformCallbackFailed: Failed to invoke transformation function.`
A hash map callback may yield.
A sorted map callback that yields is unmeasured, and Rook allows it.

## Refusals

A client is refused with `MemoryStoreService must be called from a Server.`
Studio appends a `RequestId` to some refusals of the hosted service, and Rook has none.
`ListItemsAsync` with a count of 0 raises the expiration refusal, which is what Studio does.
An empty sorted map bound raises `InternalError: Unknown Error.`

## Hash map pages

`ListItemsAsync` pages follow the service's partitions, so a page may be empty or short while `IsFinished` is false.
Rook's pages are full and in key order.
Advancing past the last page raises `InternalError: Unknown Error.`

## Sorted map bounds

A bound with a key and no sort key stands where an item without a sort key would, after every sort key.
So an exclusive lower bound of a key leaves only items without a sort key.
An upper bound of a key alone is unmeasured, and Rook orders it the same way.
