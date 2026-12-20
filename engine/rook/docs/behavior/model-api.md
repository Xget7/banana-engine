# Model persistent players and legacy orientation

Not yet checked against Studio: written from the local Creator Hub
snapshot on 2026-12-18 (reflection 0.744.0.7441077); automated tests are
offline.

## Persistent players

Creator-docs `Model:AddPersistentPlayer(playerInstance?)`,
`Model:GetPersistentPlayers()` and
`Model:RemovePersistentPlayer(playerInstance?)` describe persistence for
streamed models under `ModelStreamingMode.PersistentPerPlayer`.

Rook implements the player list on each DataModel:

- `AddPersistentPlayer` records the Player once, in first-add order.
  A
  missing or nil argument, or an Instance that isn't a Player, does
  nothing (as `BasePart:SetNetworkOwner` treats its optional player).
  A non-Object argument raises `Unable to cast value to Object`.
- `RemovePersistentPlayer` drops that Player if recorded; the same
  nil/non-Player/no-op and cast rules apply.
- `GetPersistentPlayers` returns an array of Player instances still in
  the DataModel, in recorded order.
  From a LocalScript it returns only
  the persistent LocalPlayer; from a Script it returns every persistent
  Player.
- Destroying a Player or Model drops its stored entries; cloning a Model
  doesn't copy the list.

Limits: Rook has no instance streaming, so adding or removing a
persistent player does not change what is streamed, doesn't depend on
`ModelStreamingMode`, doesn't replicate the list to clients and doesn't
fire `Workspace.PersistentLoaded`.
Those are next comparison cases.

## Identity orientation methods

Creator-docs marks both methods deprecated and says they remain so
legacy scripts don't throw and do nothing when called.
Rook accepts both
on Model, returns no values and leaves every descendant's CFrame, size,
children and pivot unchanged.
Calling either with a non-Model receiver
still raises the usual member-call error.
