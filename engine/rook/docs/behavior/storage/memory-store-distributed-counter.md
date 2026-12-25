# MemoryStoreDistributedCounter

Measured in Studio 0.751.0.7511598, in an unpublished place and in a private published place with API access, sets `hosted` and `storage-published`.
None of this is a result from a live Roblox server.

`MemoryStoreService:GetDistributedCounter` raises `MemoryStoreDistributedCounter is not enabled.` on the server and on a client, for a valid name and for an empty one.
A missing name raises `Argument 1 missing or nil`.
No counter can be obtained, so Rook implements neither `GetAsync` nor `IncrementAsync`.
Their behavior is unmeasured.
