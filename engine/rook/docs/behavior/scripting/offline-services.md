# Services Rook cannot reach

Not yet checked against Studio: written on 2026-12-22 from Creator Hub and the pinned 0.744 dump.
Each section names the harness probe that asks Studio the open questions.

These members are open to game scripts but need Roblox's servers, an account, a voice connection, a video decoder or a generation backend.
Rook has none of them, so each call checks its arguments and then raises.
None returns invented content.

The order is always the same: arguments by their declared types, then the side the documentation names, then the refusal.
The texts are `<Class>:<method> can only be called on the <side>` and `<Class>:<method> requires Roblox web services and is not available offline`, in Rook's own wording.
The code is `api/methods/offline.rs`.

## AvatarCreationService

`GenerateAvatar2DPreviewAsync`, `GenerateAvatarAsync`, `PromptCreateMakeupAsync`, `PromptSelectAvatarGenerationImageAsync` and `RequestAvatarGenerationSessionAsync` belong to the server, `LoadAvatar2DPreviewAsync` to a client.
The remaining ones raise the refusal on both sides: `AutoSetupAvatarAsync`, `GetBatchTokenDetailsAsync`, `GetValidationRules`, `LoadGeneratedAvatarAsync`, `PromptCreateAvatarAssetAsync`, `PromptCreateAvatarAsync` and the three `ValidateUGC` methods.
`PrepareAvatarForPreviewAsync` needs no server.
Creator Hub says it regenerates hidden surface removal data and updates attachment points after a `WrapDeformer` changed an avatar's meshes.
Rook checks the model, then returns without changing it (Inference: no Studio capture has a model that passes the checks).
Rook keeps no hidden surface removal data, and it does not move attachments after a deformation.
A model whose Humanoid has no `HumanoidRootPart` part is refused with `Humanoid has no HumanoidRootPart.` (measured, `studio-queue-9/reviews`, `avatar_prepare_local`).

Probe: `studio-queue-3/creation/avatar_creation`.
It names every method and calls only `PrepareAvatarForPreviewAsync`, on a local model.

## TextGenerator

`Seed`, `SystemPrompt`, `Temperature` and `TopP` keep their values.
Creator Hub limits `Temperature` to 0.4 to 1 and `TopP` to 0.5 to 1.
Rook clamps them (Inference: the page gives the range, not what happens outside it).
`GenerateTextAsync` always raises the refusal.

Probe: `studio-queue-3/creation/text_generator`.

## VoiceChatService

`GetChatGroupsAsync` belongs to the server and raises the refusal.
`IsVoiceEnabledForUserIdAsync` takes the local player's id on a client and the id of a player in the server on a server (Creator Hub).
Another id is refused by name, and a valid one raises the refusal, because only Roblox knows the answer.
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

No Studio test session runs in Rook.
`CanLeaveTest` is false and `GetTestArgs` is nil.
`AddPlayers` and `EndTest` belong to the server and `LeaveTest` to a client (Creator Hub), and each raises that no session is running.
`ExecutePlayModeAsync`, `ExecuteRunModeAsync` and `ExecuteMultiplayerTestAsync` belong to plugins.

Probe: `studio-queue-3/studio-only/studio_tests`.
It calls neither `EndTest` on a server nor `LeaveTest` on a client, because either would end the session.
