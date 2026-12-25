# MemoryStore

Measured in Studio 0.751.0.7511598 in a private published place with API access, set `storage-published`, two Play sessions.
None of this is a result from a live Roblox server.

## Returned values

A hash map read that finds nothing, a cancelled hash map update and a queue read that finds nothing return no values.
A sorted map read that finds nothing returns `nil nil`.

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
