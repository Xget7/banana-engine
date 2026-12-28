# MessagingService

Measured in Studio 0.751.0.7511598 in a private published place with API access, set `storage-published`, two Play sessions.
None of this is a result from a live Roblox server.

## Refusals

An empty topic raises `MessagingService: Topic names cannot be empty.`
A function or an Instance in a message raises `Cannot publish message, can only accept valid UTF-8 characters.`
A message over 1 kB raises `Cannot publish, data exceeded 1kb`.
Delivery between two servers is unmeasured.

## Without Roblox

Rook delivers within one server and sends nothing outside it, so `PublishAsync` succeeds although no other server can receive the message.
Studio 0.751 in an unpublished place left `PublishAsync` and `SubscribeAsync` pending (set `hosted`, rows `BE-120`).
