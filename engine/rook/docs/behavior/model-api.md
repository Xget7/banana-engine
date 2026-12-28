# Model persistent players and legacy orientation

Checked against Studio 0.751 on 2026-12-22, in two Play sessions, for the persistent player methods on models outside the DataModel.
The rest was written from the local Creator Hub snapshot on 2026-12-18 (reflection 0.744.0.7441077).

## Persistent players

Creator-docs `Model:AddPersistentPlayer(playerInstance?)`,
`Model:GetPersistentPlayers()` and
`Model:RemovePersistentPlayer(playerInstance?)` describe persistence for
streamed models under `ModelStreamingMode.PersistentPerPlayer`.

Rook implements the player list on each DataModel:

- `AddPersistentPlayer` records the Player once, in first-add order.
  A missing or nil argument, or an Instance that isn't a Player, raises `PersistentPerPlayer player not specified.` (measured in Play on 2026-12-22).
  A non-Object argument raises `Unable to cast value to Object`.
- `RemovePersistentPlayer` drops that Player if recorded; the same
  errors apply (measured for an Instance that isn't a Player, Inference for nothing).
- On a client both methods raise `PersistentPerPlayer API can only be called from the Server.` for a real Player, after the argument errors above.
  `GetPersistentPlayers` works there (measured).
- On the server both methods succeed on a Model outside the DataModel and record nothing (measured).
- `GetPersistentPlayers` returns an array of Player instances still in
  the DataModel, in recorded order.
  From a LocalScript it returns only
  the persistent LocalPlayer; from a Script it returns every persistent
  Player.
- Destroying a Player or Model drops its stored entries; cloning a Model
  doesn't copy the list.

A player on the list of a `PersistentPerPlayer` model is sent it whole and keeps it ([instance streaming](replication.md#instance-streaming)).
Limits: the list doesn't replicate to clients, `Workspace.PersistentLoaded` doesn't fire, and on a `Model` in another mode the list changes nothing.
What the list holds for a Model in the DataModel is not measured either.
A server probe that adds a Player to a parented Model, once with the `Default` streaming mode and once with `PersistentPerPlayer`, would settle it.

## Identity orientation methods

Creator-docs marks both methods deprecated and says they remain so
legacy scripts don't throw and do nothing when called.
Rook accepts both
on Model, returns no values and leaves every descendant's CFrame, size,
children and pivot unchanged.
Calling either with a non-Model receiver
still raises the usual member-call error.
