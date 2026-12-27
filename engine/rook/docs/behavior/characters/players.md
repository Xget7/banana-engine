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
  Without an R15 rig file an R15
  model is Rook's [stand-in](rigs.md#the-stand-in-r15).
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

`NumPlayers` and `numPlayers` count the Players, on the server and the client (measured in Studio 0.751 Play on a client with one player, probe `sweep-04`).

## Legacy data persistence

Measured on 2026-12-26 in an unpublished place, on the server and on the client with the same rows.
`Save*` and `Load*` for Boolean, Number, String and Instance check their arguments and keep nothing.
A load answers `false`, `0`, `""` or `nil`, also right after a save of the same key.
`WaitForDataReady` returns `true` while `DataReady` stays `false`.
The lowercase spellings behave the same.
A key only has to be present and not `nil`.
A value that is missing raises `Argument 2 missing or nil`, and `SaveInstance` accepts an explicit `nil`.
`SaveBoolean` takes a boolean or a number, `SaveNumber` also a string that reads as a number, `SaveString` any value and `SaveInstance` an Instance.
What a published place stores is not verified.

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

The six `Player` friend calls and `Player:PromptAgeCheck` check their arguments and then raise `Player:<name> requires Roblox web services and is not available offline`.
`GetFriendsOnline` raises `Unable to cast string to int` for text, and `IsBestFriendsWith` raises `Argument 1 missing or nil` or `Unable to cast string to User`.
What these calls answer with a valid argument is not verified, because it would read a real account.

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
2026-12-19 from Creator Hub snapshot 2026-12-18T21:25:37Z and compared
with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/member-rows-2`,
probe `player_view`).
Roblox documents a world-space
CFrame from the mobile device camera looking at the player's character,
or `CFrame.identity` when no camera information is available or the
camera is off.
Rook has no mobile device camera feed, so a client asking about any Player
gets `CFrame.identity`.
A value that is not an Instance raises `Unable to cast value to Object` on both sides.
After that a server raises `GetDeviceCameraCFrame must be called from the client`, and a client given nothing, nil or an Instance that is not a Player raises `No player specified` (all measured).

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
On a client, a player who joins fires `Players.PlayerAdded` (measured in
Studio 0.751, set `multi-client/replication`), and another player's `Character` change fires that player's
`CharacterRemoving` and `CharacterAdded`.
When a player leaves, the character leaves Workspace before
`Players.PlayerRemoving`: the server's handler sees it unparented, and another
client sees the parent become nil, then `CharacterRemoving`, then
`PlayerRemoving` with `Character` nil (measured in Studio 0.751 with two
clients, set `multi-client/replication`). A kick takes the same order (Inference).
The leaving client's own events are unchanged.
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
With `Workspace.StreamingEnabled` false both methods raise, on the server and on a client, `Workspace.StreamingEnabled is false, cannot AddReplicationFocus` or the same text ending in `RemoveReplicationFocus` (measured in Studio 0.751.0.7511598 Play, harness `out/relay-coverage/world-batches/paired`, probe `focus`).

Arguments are checked before the streaming setting and the client no-op.
A `nil` part or an Instance that is not a `BasePart` raises `Invalid replication focus` (measured with streaming off, same probe).
A missing part raises `Argument 1 missing or nil` and a non-Instance value raises `Unable to cast value to Object`.
Inference: the argument texts are the same with streaming on.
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

## Camera state

Implemented 2026-12-21 for BE-106 against Creator Hub snapshot
2026-12-18T21:25:37Z (`Player.md` SHA-256
`96dbb5e6a2ec1974ed3402497f37743dcea2f931d24c7dbd5a72eedace40296e`,
lines 1951-1998) and pinned reflection 0.744.0.7441077, where
`Player:GetCameraState()` returns a Dictionary, has Security None,
Capabilities Players, Thread Safety Safe and Simulation Access true.
Creator Hub documents `CFrame`, `FieldOfView` and `ViewportSize` fields,
requires Server Authority, limits client calls to `Players.LocalPlayer`
and says the server reads a Player's replicated camera state.

Rook checks the internal `Workspace.AuthorityMode` property for `Server`
before doing anything else; otherwise it raises
`GetCameraState requires Server Authority to be enabled` (Inference: the
exact Studio error for an Automatic-mode place is unmeasured).
The pinned
0.744 reflection marks `Workspace.AuthorityMode` RobloxScriptSecurity and
not scriptable, while the Creator Hub snapshot documents it ReadWrite
Security None; Rook's default is `Automatic` (`Enum.AuthorityMode` 1).
A game script reads it and a write is refused for lacking
`PluginOrOpenCloud` (Studio capture 2026-12-22).
Rook does not implement Server Authority prediction or camera state
replication.

On a client, the method only accepts the local Player; another Player
raises `GetCameraState can only be called on the local player from the
client` (Inference).
A valid call returns a fresh table with the current
camera's `CFrame`, clamped `FieldOfView` and `ViewportSize` (using the
same property views as `Camera`; a missing or destroyed
`Workspace.CurrentCamera` raises `Workspace.CurrentCamera is not
available`).
Changing the result does not affect later calls, and later
camera changes are read on the next call.

On a server with Server Authority the method returns a table, as Studio does.
Rook does not replicate client camera state, so the table holds an identity CFrame, a field of view of 70 and a viewport of 1 by 1.
The method has no
stored per-player state to clean up on leave or rejoin; a reconnected
client reads its own current camera.
Client camera state, LocalPlayer
restriction, two-client isolation, leave and rejoin are covered by
`rook-engine` test `get_camera_state_returns_local_camera_on_clients_and_answers_the_server_and_denies_other_players`
and `rook-lua` tests `player_get_camera_state_returns_local_camera_state_and_denies_other_players`
and `player_get_camera_state_requires_server_authority_and_a_server_reads_a_table`.

Limits: server-side replicated camera state, Server Authority mode
behavior, exact Studio LocalPlayer error wording and real client
input-stream synchronization remain unimplemented or unmeasured.
The
Automatic-mode denial text `GetCameraState requires Server Authority to
be enabled` matches the coordinator's Studio 0.751.0.7511598 captures in
the harness `world-batches/night1/authority` and `camera-rebuilt`
batches (both sides returned `Enum.AuthorityMode.Automatic` and the same
denial).
A safe paired probe for remaining cases is prepared at
`out/relay-coverage/world-batches/night1/player/cases/{server,client}/probes/check.luau`
in the harness repository.

## Avatar rules loading

`Player:LoadCharacterWithAvatarRulesAsync(avatarRules)` is implemented
2026-12-21 for BE-106 against Creator Hub snapshot 2026-12-18T21:25:37Z
(`Player.md` SHA-256
`96dbb5e6a2ec1974ed3402497f37743dcea2f931d24c7dbd5a72eedace40296e`,
lines 2629-2664; `AvatarRules.md` and category pages) and pinned reflection
0.744.0.7441077, where the function takes one Variant parameter, returns
null, has Yields, Security None and Capabilities AvatarAppearance/Players.

The method validates its argument before client authorization.
Missing
or nil raises `Argument 1 missing or nil`; a value that is neither a table nor an `AvatarRules` raises `Argument 1 is invalid: expected an 'AvatarRules' instance or a table describing one`. Tables and `AvatarRules` instances must contain at least
one category object and at most one of each category, no unknown
children, no children inside category objects, and valid property names
and enum values.
A client call with a valid tree raises
`LoadCharacter can only be called by the backend server` (Inference,
matching the measured `LoadCharacter` prefix).
Validation leaves the
current character and avatar cache untouched.

Rook applies `AvatarBodyRules.AvatarType` (`R6`, `R15`, `PlayerChoice`), `AvatarCollisionRules`, `AvatarAccessoryRules` and `AvatarClothingRules`.
An omitted `AvatarBodyRules` uses the experience's `StarterPlayer.GameSettingsAvatar`; an empty one, or one without `AvatarType`, uses the documented default `R15`.
The rules apply only to that one spawn: `LoadCharacterAsync` and automatic respawn use the experience avatar type and no rules.
With `StarterPlayer.LoadCharacterAppearance` or `Player.CanLoadCharacterAppearance` false only `AvatarBodyRules.AvatarType` applies (measured in Studio 0.751.0.7511598 for R6 and R15, with no `CollisionPart`; accessory and clothing rules with appearance off are unmeasured).
A `StarterCharacter` is used as it is and no rule applies.
The spawn follows the normal load lifecycle and avatar cache.
With an `avatar` web endpoint and no cached look, the load waits for the avatar answer and then applies the rules; the cached avatar is reused as for `LoadCharacterAsync`.

`Humanoid:ApplyAvatarRulesAsync(avatarRules?)` takes the same tree and applies it to the character as it is.
It ignores `AvatarType`, and calling it with nil applies the default rules.
It yields only when an override names an asset that has to be loaded.

### Asset overrides

An accessory override of `-1` keeps the player's item, `0` removes it and a positive id replaces it.
A clothing override of `0` or less changes nothing; a positive one replaces its slot and takes off the other clothing (measured in Studio 0.751.0.7511598).
The class reference gives `-1` as the default of all 26 override properties, while the pinned 0.744 database holds `0` for them.
Neither loading nor saving keeps these properties, so Rook reads the pinned value as a missing one and returns `-1` (`rook-reflection/src/supplement.rs`).
An R6 character takes only the classic shirt, pants and T-shirt overrides.
`ClassicPantsOverride`, `ClassicShirtOverride`, `ClassicTShirtOverride`, `LeftShoeAccessoryOverride` and `RightShoeAccessoryOverride` are aliases of the names in the pinned database.
An error about one of them uses the current name, whichever name the script gave.

### Accessory rules

`EnableSound`, `EnableVFX` and `EnableEmissives` act on what the character wears when the rules are applied, so an accessory added later keeps its effects.
`AccessoryMode.CustomLimit` measures each rigid accessory against a box around the body, and `LimitMethod` removes it or shrinks its Handle.
Layered accessories are outside this limit.
`EnableSpawnEffects` can be read, set and applied, but Rook has no spawn effects for it to turn off.

### Rejected settings

`AvatarAnimationRules`, the `PreviewScale` and `PreviewRemove` limit methods, the deprecated `Custom*` settings and every `AvatarBodyRules` property other than `AvatarType` raise an error that names each one.
A rejected tree changes nothing on the character.
These rejections are local limits, not Studio behavior.

Inference: the limit box is the union of the body parts without `HumanoidRootPart`, aligned to the root; limits compare with a tolerance of 0.001 studs; an overridden item is removed before its replacement arrives; ids below `-1` and negative or non-finite percentages are invalid.
Studio has not measured any accessory or clothing rule, repeated application, override timing or failure, or the error wording.
A tool equipped after the rules are applied is not covered by the single collider.

Regression tests are in `crates/rook-lua-characters/src/tests/characters/avatar_rules.rs`, `crates/rook-engine/src/tests/characters/avatar_rules.rs` and `crates/rook-formats/tests/avatar_rules.rs`.

## StarterPlayer scriptability

Verified 2026-12-19 against Creator Hub snapshot 2026-12-18T21:25:37Z
and the 0.744.0.7441077 reflection database. `StarterPlayer.EnableDynamicHeads`
(type `LoadDynamicHeads`) and `StarterPlayer.LoadCharacterLayeredClothing`
(type `LoadCharacterLayeredClothing`) exist internally with the enum
item `Default`, but are unavailable to game scripts: reading or writing
either raises `<name> is not a valid member of StarterPlayer "StarterPlayer"`.
The methods `GetLoadCharacterLayeredClothing` and
`SetLoadCharacterLayeredClothing` read and write that second property for a caller with the PluginOrOpenCloud capability.
A game script calling either raises `The current thread cannot call '<name>' (lacking capability PluginOrOpenCloud)` before its arguments are checked.
Both methods and the denied properties match Studio 0.751.0.7511598 Play on server and client, 2026-12-22 (harness `out/relay-coverage/member-rows`, probe `starter_player`).

## Verification

- `rook-lua` tests `tests/characters/players_api.rs`: valid and invalid
  calls for every member, offline answers, server-only denials, the
  disabled ban flag, the unavailable properties, `GetCameraState`
  authority/LocalPlayer/copy behavior, and `LoadCharacterWithAvatarRulesAsync`
  table/instance validation and client denial.
- `rook-engine` tests `tests/characters/players.rs`: spawn, kick and
  removal signals, late and rejoined clients, two-client isolation,
  respawn cancellation, option limits, `GetJoinData` on server and two
  clients (empty direct-join state, copy isolation, invalid callers,
  rejoin cleanup), `GetCameraState` on server and two clients with leave
  and rejoin, `LoadCharacterWithAvatarRulesAsync` rig/collision rules,
  one-spawn-only behavior, automatic respawn, invalid-tree isolation,
  appearance-off and StarterCharacter skips, avatar fetch wait, client
  denial and two-client replication, and the web endpoint shapes.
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

## Presence and DeviceTrustLevel

`Player.Presence` is `Loading` until the player's client has loaded and `Connected` after (creator-docs).
`Player.DeviceTrustLevel` stays `Pending`, because Rook has no device to check.
A script cannot write either one: `Presence` refuses for lacking the `RobloxEngine` capability and `DeviceTrustLevel` as read only (measured 2026-12-22, harness probe `player/player_properties`).
