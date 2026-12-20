# ReplicatedFirst

Not yet checked against Studio: written from the local Creator Hub
snapshot on 2026-12-19 (reflection 0.744.0.7441077); automated tests are
offline.

## RemoveDefaultLoadingScreen

Creator-docs `ReplicatedFirst:RemoveDefaultLoadingScreen()` immediately
removes Roblox's default loading screen and returns nothing.
Rook draws
no default loading screen, so the call records that removal was requested
on the calling DataModel:

- `RemoveDefaultLoadingScreen` is a real member (no longer accepted and
  ignored), returns no values, ignores extra arguments, and repeated calls
  keep the state set.
- The state is local to each DataModel: a server call doesn't replicate to
  clients, one client's call doesn't reach another, a late join starts
  unset, and a reconnecting client starts unset until its script calls the
  method again.
  The host's view can read
  `World::default_loading_screen_removed`.
- Calling the method function with an instance of another class as `self`
  fails as `Expected ':' not '.' calling member function
  RemoveDefaultLoadingScreen`.

## Restricted members

`IsDefaultLoadingGuiRemoved`, `IsFinishedReplicating`,
`SetDefaultLoadingGuiRemoved`, `DefaultLoadingGuiRemoved`,
`FinishedReplicating` and `RemoveDefaultLoadingGuiSignal` carry
`RobloxScriptSecurity` in the local reflection member list
(`members.json`); the Creator Hub class page omits them.
Game scripts are
denied with the usual `lacking capability RobloxScript` error, as
recorded in the tests.
Core code can read `IsDefaultLoadingGuiRemoved`,
which reflects the same local state; the remaining restricted methods and
events are not implemented or fired, because Rook has no default loading
screen or replication-finish handshake to drive them.

## Isolation tests

Offline coverage lives in `rook-lua`'s
`tests/scripting/replicated_first.rs` and `rook-engine`'s
`tests/replication/two_clients.rs`: two clients, a late join, a
disconnect and a rejoin keep separate loading-screen state, and all game
calls and denials are checked on valid and invalid receivers.
