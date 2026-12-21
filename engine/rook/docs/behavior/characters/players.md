# The Players service

Implemented 2026-12-19 from Creator Hub snapshot
2026-12-18T21:25:37Z; these paths have not been compared in Studio yet
(untested).
Rook's local answers are inferred from the documented
contracts and the existing web endpoints.

## Models and descriptions

- `Players:CreateHumanoidModelFromDescriptionAsync(description, rigType,
  assetTypeVerification?)` and the deprecated synchronous
  `CreateHumanoidModelFromDescription` require a `HumanoidDescription`, a
  `HumanoidRigType` item (R6 or R15) and, when passed, an
  `AssetTypeVerification` item.
  They build a detached `Model` with its
  `PrimaryPart` set to the root, dress it from the description's colors,
  scales and worn assets, copy the description under the `Humanoid` and
  apply its nested `AccessoryDescription` and `MakeupDescription`
  children ([looks](looks.md#descriptions)).
  Without an R15 rig file the
  builder falls back to R6.
  Asset ids in the description are not fetched
  here, and `UseAvatarSettings` / `AvatarRules` are not applied to a
  newly built model (Inference; a limit of this implementation).
- `Players:CreateHumanoidModelFromUserIdAsync(userId)` and the deprecated
  `CreateHumanoidModelFromUserId` ask `avatar/v1/users/{id}/avatar` for
  the user's look and build it like a description.
  With no `avatar`
  endpoint they use Roblox's classic default look.
- `Players:GetHumanoidDescriptionFromOutfitIdAsync(outfitId)` and the
  deprecated `GetHumanoidDescriptionFromOutfitId` ask
  `avatar/v1/outfits/{id}/details` and read the answer into a new
  `HumanoidDescription`.
  With no endpoint they raise
  `HttpError: ConnectFail`, as a failed web call does.
- `Players:GetCharacterAppearanceAsync(userId)` asks the same avatar URL
  and returns a detached empty `Model`; it does not fetch or attach the
  avatar's asset models yet.

All of these raise the usual argument errors for a missing or wrong
number, a non-`HumanoidDescription` first argument, or an invalid enum
argument.
The deprecated names behave like their `Async` counterparts.

## Friends and profile configuration

- `Players:GetFriendsAsync(userId)` returns a `FriendPages` whose entries
  are `{Id, Username, DisplayName}` tables from
  `friends/v1/users/{id}/friends` (`data[]`).
  With no `friends` endpoint
  it is an empty finished `FriendPages`.
  It is available on server and
  client scripts.
- `Players:GetProfileConfigurationFromUserIdAsync(userId)` is server-only
  and raises for client scripts.
  It asks
  `users/v1/users/{id}/profile-configuration` and returns a dictionary
  with `BackgroundAssetId` and `FrameAssetId` when the answer has
  `backgroundAssetId` and `frameAssetId`; with no `users` endpoint it is
  an empty dictionary.

## Ban API

`Players:BanAsync(config)`, `Players:UnbanAsync(config)` and
`Players:GetBanHistoryAsync(userId)` are server-only.
Client scripts
raise `Players:<name>() can only be called by the backend server`.
Configuration validation follows Creator Hub: `UserIds` is an array of
1 to 50 positive whole numbers, `Duration` is `-1` or a positive whole
number in seconds, `DisplayReason` is a string up to 400 characters and
`PrivateReason` one up to 1000, and the optional booleans
(`ApplyToUniverse`, `ExcludeAltAccounts`, `ApplyDeviceBlock`) must be
booleans.
They require `Players.BanningEnabled`; when it is false they
raise `Banning is not enabled for this experience`.
Rook has no ban
backend yet, so a valid enabled call raises `HttpError: ConnectFail`
after validation instead of faking a ban.

`Players.BanningEnabled` and `Players.UseStrafingAnimations` are
unavailable to game scripts in the 0.744 reflection database: reading
either raises `... is not a valid member of Players "Players"`.
Like
Studio's properties window, Rook keeps their internal defaults
(`BanningEnabled` true, `UseStrafingAnimations` false) without exposing
them to Luau.

## Player view

`PlayerViewService:GetDeviceCameraCFrame(player?)` is implemented
2026-12-19 from Creator Hub snapshot 2026-12-18T21:25:37Z and has not
been compared in Studio (untested).
Roblox documents a world-space
CFrame from the mobile device camera looking at the player's character,
or `CFrame.identity` when no camera information is available or the
camera is off.
Rook has no mobile device camera feed, so every valid
call (no argument, `nil`, a Player or a destroyed Player) returns
`CFrame.identity` on server and client.
A non-`Player` Instance is
refused with `invalid argument #1 ... (Player expected, got Instance)`;
a non-Instance value raises `Unable to cast value to Object`.

## Player lifecycle

`Player:DistanceFromCharacter(point)` reads the distance from the
character's `Head` (or 0 without a character or Head);
`Player:Kick(message)` removes a connected player from server scripts.
`Player:LoadCharacterWithHumanoidDescriptionAsync(description, assetTypeVerification?)`
and the deprecated `Player:LoadCharacterWithHumanoidDescription` are
server-only description loads documented in
[looks](looks.md#loading-with-a-humanoiddescription).
A manual `LoadCharacter` while a dead character waits to respawn cancels
the pending respawn: a dead entry is dropped once the player's current
Humanoid is another one.
A client script may kick only its own `LocalPlayer`.
A kick queues one
removal per player, fires `Players.PlayerRemoving` with
`Enum.PlayerExitReason.CreatorKick` then the player's
`CharacterRemoving`, destroys the player and character on the server
and every client, stops the kicked client, and cancels pending spawns,
respawns and awaiting server invokes.
A custom message over 500 bytes is
replaced by the default notice; a host disconnect uses `Unknown` and is
idempotent.
`Player:GetJoinData()` returns how the player joined as a dictionary.
A direct join carries no arrival data, so the dictionary is empty: no
`SourceGameId`, `SourcePlaceId`, `ReferredByPlayerId`, `Members`,
`TeleportData`, `LaunchData` or `GameJoinContext` is invented.
Each call builds a fresh copy, so a changed result does not reach the next call or another player.
The state belongs to one Player and is dropped when it leaves, so a rejoined player starts clean.
It answers on the server and the client; Creator Hub limits teleport data to the server.
Calling it with a non-Player `self` raises `Expected ':' not '.' calling member function GetJoinData`.

## Replication focus

`Player:AddReplicationFocus(part)` and
`Player:RemoveReplicationFocus(part)` are implemented from Creator Hub
snapshot 2026-12-18T21:25:37Z (`Player.md` SHA-256
`96dbb5e6a2ec1974ed3402497f37743dcea2f931d24c7dbd5a72eedace40296e`,
lines 1812-1838 and 2792-2812) and pinned reflection 0.744.0.7441077.
Both declare one required `BasePart` parameter, return `()`, have no
security field and run in both server and client script contexts.

On the server, when `Workspace.StreamingEnabled` is true, a valid call
records `part` as an additional replication focus for that `Player`.
Repeated adds of the same part do not duplicate it; an unknown or
repeated remove does nothing.
Each player has an independent list, and a
destroyed part is removed from every player's list.
Leaving clears the
player's list, so a rejoined player starts empty and a late join has no
earlier foci.
On a client DataModel both methods validate their argument
and then have no effect, matching Creator Hub's server-only note; no
player's client receives the server's focus list.
With streaming
disabled both methods are valid no-ops on the server.

Arguments are checked before the client no-op: a missing or `nil` part
raises `Argument 1 missing or nil`, a non-Instance value raises
`Unable to cast value to Object`, and an Instance that is not a
`BasePart` raises `Argument 1 is invalid: expected 'BasePart' instance
type` (Inference, matching the measured typed-Instance error wording).
A destroyed receiver or part is ignored rather than stored; an unparented
live `BasePart` is accepted because only destruction is checked
(Inference).
Calling either method on a non-`Player` receiver raises the
usual invalid-member error.

Rook has no instance streaming, so even with `StreamingEnabled` true
these calls do not stream parts or terrain, change network ownership,
change update rates or replicate anything to clients; the per-player
list is offline bookkeeping only. `RequestStreamAroundAsync`,
`Player.ReplicationFocus` semantics and streaming radii are outside this
slice and still have no streaming behavior in Rook.

## StarterPlayer scriptability

Verified 2026-12-19 against Creator Hub snapshot 2026-12-18T21:25:37Z
and the 0.744.0.7441077 reflection database. `StarterPlayer.EnableDynamicHeads`
(type `LoadDynamicHeads`) and `StarterPlayer.LoadCharacterLayeredClothing`
(type `LoadCharacterLayeredClothing`) exist internally with the enum
item `Default`, but are unavailable to game scripts: reading or writing
either raises `<name> is not a valid member of StarterPlayer "StarterPlayer"`.
The ephemeral documented methods `GetLoadCharacterLayeredClothing` and
`SetLoadCharacterLayeredClothing` are not in the 0.744 class members and
raise `... is not a valid member of StarterPlayer "StarterPlayer"` too.
No bindings were added; the denials hold on server and both clients.

## Verification

- `rook-lua` tests `tests/characters/players_api.rs`: valid and invalid
  calls for every member, offline answers, server-only denials, the
  disabled ban flag, and the unavailable properties.
- `rook-engine` tests `tests/characters/players.rs`: spawn, kick and
  removal signals, late and rejoined clients, two-client isolation,
  respawn cancellation, option limits, `GetJoinData` on server and two
  clients (empty direct-join state, copy isolation, invalid callers,
  rejoin cleanup) and the web endpoint shapes.
- `rook-engine` tests `tests/replication/player_focus.rs`:
  server argument validation and repeated add/remove, disabled-streaming
  no-ops, destroyed-part cleanup, two-client authorization where client
  calls are no-ops and the server list stays authoritative, and
  per-player lifetime through destroy, leave, rejoin and late join.
- Conformance cases `characters/direct_join_readers`,
  `characters/direct_join_client` and `characters/lifecycle_two_clients`
  record Rook's direct-join join and teleport readers, head distance and
  headless outcome, two clients, a late join, a disconnect and a rejoin.
  Their traces are under `conformance/observed/`; no Studio baseline has
  been recorded.
- Studio comparison is still untested for these new paths, including the
  replication-focus error text, server/client authorization and focus
  cleanup; the existing spawning and character observations remain in
  [spawning](spawning.md), [rigs](rigs.md) and [looks](looks.md).
