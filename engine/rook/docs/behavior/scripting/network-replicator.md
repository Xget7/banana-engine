# NetworkReplicator

Not yet checked against Studio: written from the local Creator Hub
snapshot on 2026-12-19 (reflection 0.744.0.7441077); automated tests are
offline.

## Instances

Creator-docs describe `NetworkReplicator` as the engine-managed connection
object, with `ServerReplicator` on the server for one connected client and
`ClientReplicator` on that client for the server connection.
Rook creates
them without a network transport:

- On the server, `ServerHost::join` creates one `ServerReplicator` child of
  `NetworkServer` per joined client, before `PlayerAdded` fires; the
  replicator's target is that client's `Player`. `PlayerRemoving` still
  sees the target; after removal the replicator is destroyed and gone from
  `NetworkServer`.
- On each client, `ClientHost::new` creates one `ClientReplicator` child of
  `NetworkClient` whose target is the client's `LocalPlayer`.
  On
  disconnect/kick the replicator is removed and torn down.
  A late join or
  rejoin creates its own replicator; no client sees another client's
  replicator, and neither side has the other side's network service.
- Names default to the class names. `NetworkReplicator`, `ServerReplicator`
  and `ClientReplicator` are `NotCreatable`: `Instance.new` refuses them.

## GetPlayer

`NetworkReplicator:GetPlayer()` returns the `Player` associated with the
connection: the remote client's on a `ServerReplicator`, the local player
on a `ClientReplicator`.
It returns `nil` when the replicator has no
target player (removed or destroyed) and ignores extra arguments.
Calling
the method function with an instance of another class as `self` raises
`Expected ':' not '.' calling member function GetPlayer`.
The method is
Security None, so game scripts on both sides can call it.

## Verification

`rook-lua`'s `tests/scripting/network_replicator.rs` covers valid calls,
extra arguments, wrong self, `Instance.new` denial, unassigned and torn
down replicators. `rook-engine`'s
`tests/replication/two_clients.rs` covers two clients, a late join, a
disconnect and a rejoin: server and client counts, per-connection player
identity, and no cross-client visibility.
Studio comparison and a real
network transport remain open.
