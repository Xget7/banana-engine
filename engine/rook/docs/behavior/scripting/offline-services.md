# Services Rook cannot reach

Written on 2026-12-22 from Creator Hub and the pinned 0.744 dump.
Each section names the harness probe that asks Studio the open questions.

These members are open to game scripts but need Roblox's servers, an account, a voice connection, a video decoder or a generation backend.
Rook has none of them, so each call checks its arguments and then raises.
None returns invented content.

The order is always the same: arguments by their declared types, then the side the documentation names, then the refusal.
The texts are `<Class>:<method> can only be called on the <side>` and `<Class>:<method> requires Roblox web services and is not available offline`, in Rook's own wording.
Members whose side refusal was measured in Studio raise that text instead ([platform services](platform-services.md)).
The code is `api/methods/offline.rs`.

## AvatarCreationService

`GenerateAvatar2DPreviewAsync`, `GenerateAvatarAsync`, `PromptCreateMakeupAsync`, `PromptSelectAvatarGenerationImageAsync` and `RequestAvatarGenerationSessionAsync` belong to the server, `LoadAvatar2DPreviewAsync` to a client.
The remaining ones raise the refusal on both sides: `AutoSetupAvatarAsync`, `GetBatchTokenDetailsAsync`, `LoadGeneratedAvatarAsync`, `PromptCreateAvatarAssetAsync`, `PromptCreateAvatarAsync` and the three `ValidateUGC` methods.
`GetValidationRules` returns the table Studio 0.751.0.7511605 gave on 2026-12-28, equal on both sides in two Play sessions (590 rows, `close91/rules99` of the Studio evidence).
The values are data of that version, in `api/luau/avatar_rules.luau`, and Roblox may change them.
Each call returns a new table, nested tables included, so a script's change does not reach the next reader (measured on both sides, `rules99/fresh.json`).
With nothing passed, the three `ValidateUGC` methods raise `Argument 2 missing or nil`, and a server's `LoadAvatar2DPreviewAsync` raises `AvatarCreationService:LoadAvatarPreviewImageAsync should only be called on the client.` (measured in Studio 0.751 Play).
Given an id it cannot load, `LoadGeneratedAvatarAsync` raises `Unable to find id.` on a server and `Unexpected Error.` on a client, and a client's `LoadAvatar2DPreviewAsync` raises `Unexpected Error.` (measured, `sweep-rules-services`, `rules_hosted`, with `true` as the id).

`PrepareAvatarForPreviewAsync` needs no server.
For a model that passes the checks it returns nothing and adds `NoCollisionConstraint`s (measured, `studio-queue-26/avatar-prepare`, two equal sessions on each side).
Each is named `<Part1 name>NoCollision`, is a child of its `Part0` and is enabled.

| `Part0` | `Part1` |
| --- | --- |
| `Head`, `UpperTorso` | `HumanoidRootPart` |
| `Head`, `LowerTorso` | `<Side>UpperArm` |
| `UpperTorso` | `<Side>LowerArm`, `<Side>UpperLeg`, `<Side>LowerLeg` |
| `LowerTorso` | `<Side>LowerLeg` |
| `<Side>UpperArm` | `<Side>Hand` |
| `<Side>UpperLeg` | `<Side>Foot` |
| `LeftUpperLeg` | `RightUpperLeg` |

`<Side>` is `Left` and `Right`, which makes 19 pairs.
A pair is added only when both are parts directly under the model.
Only the names count: `RigType` and joints make no difference, so a full R6 rig gets `Head` and `HumanoidRootPart` alone.
A constraint of the expected name already in `Part0` is reused: its `Part0` and `Part1` are corrected and `Enabled` stays.
A constraint of another name is left alone.
A second call adds nothing.

Creator Hub also says the call regenerates hidden surface removal data and updates attachment points for meshes a `WrapDeformer` changed.
No capture has such a mesh, and Rook does neither.
A model whose Humanoid has no `HumanoidRootPart` part is refused with `Humanoid has no HumanoidRootPart.` (measured, `studio-queue-9/reviews`, `avatar_prepare_local`).

Probes: `studio-queue-3/creation/avatar_creation`, which names every method, and the three of `studio-queue-26/avatar-prepare`.

## TextGenerator

`Seed`, `SystemPrompt`, `Temperature` and `TopP` keep their values.
Creator Hub limits `Temperature` to 0.4 to 1 and `TopP` to 0.5 to 1.
Rook clamps them (Inference: the page gives the range, not what happens outside it).
`GenerateTextAsync` always raises the refusal.

Probe: `studio-queue-3/creation/text_generator`.

## VoiceChatService

`GetChatGroupsAsync` raises `VoiceChatService:GetChatGroupsAsync is disabled.` on both sides, and `Unable to cast value to Objects` for a value that is not a table (measured).
`IsVoiceEnabledForUserIdAsync` takes the local player's id on a client and the id of a player in the server on a server (Creator Hub).
Another id is refused with Studio's text, and a valid one raises the refusal, because only Roblox knows the answer.
Rook opens no voice connection and never answers `true` or `false`.

Probe: `studio-queue-3/audio-video/voice_chat`.
It calls neither method, because both read an account.
`EnableDefaultVoice` and `UseAudioApi` refuse game scripts by the capability `PluginOrOpenCloud`.

## VideoService and VideoSampler

`CreateVideoSamplerAsync` checks that it was given content and that its options are a table, then raises what Studio does offline: `VideoSampler can only be created on the Client` on a server, and `Unable to create VideoSampler: Failed to construct AssetDelivery v3 batch request entry` on a client.
A string is taken as content, and the values inside the options are not checked before the refusal.
No script can therefore hold a `VideoSampler`, which `Instance.new` refuses.
One the engine makes has no video: `TimeLength` is 0 and `GetSamplesAtTimesAsync` returns an empty table.

Probes: `studio-queue-3/audio-video/video_service` and `video_sampler`.

## StudioTestService

A Studio test session runs only when it is asked for: `DataModel::begin_studio_test` on the server before its scripts start, or a `--! test-args <JSON>` line in a conformance case.
Without one, `CanLeaveTest` is false and `GetTestArgs` is nil.
With one, the arguments reach the server and every client, `AddPlayers` joins clients, `LeaveTest` disconnects the client that called it, and `EndTest` stops the session and keeps its value.
`AddPlayers` and `EndTest` belong to the server and `LeaveTest` to a client (Creator Hub).
A client that calls `AddPlayers` or `EndTest` gets Studio's refusal, after the argument errors.
Without a session, `AddPlayers` and `EndTest` on the server and `LeaveTest` on a client raise that no session is running.
`ExecutePlayModeAsync`, `ExecuteRunModeAsync` and `ExecuteMultiplayerTestAsync` belong to plugins.

Probe: `studio-queue-3/studio-only/studio_tests`.
It calls neither `EndTest` on a server nor `LeaveTest` on a client, because either would end the session.

Two Studio 0.751 multiplayer test sessions with two clients and the test argument 260 measured an active test (probe `be260-multi`), with the same 38 rows:

- `GetTestArgs` returns the argument on the server and on every client.
- `CanLeaveTest` is true on a client.
- `LeaveTest` returns nothing, and the server sees that player removed.
- `AddPlayers(1)` returns nothing and one more client joins; `AddPlayers(0)` raises `number of players should be integer between 1 and 8`.
- The server ends the test with `EndTest`, and the string it passes is returned to Edit.

Rook's exception: only an in-process session carries out a test, so the player and `rook-server` start none. `EndTest` stops stepping the session without measuring what Studio tears down.
What a client still runs after `LeaveTest` returns and what `EndTest` tears down are not measured.
