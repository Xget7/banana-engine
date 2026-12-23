# Member access and SecurityCapabilities

Written on 2026-12-22 from saved Studio 0.751 captures, the pinned 0.744 API dump and Creator Hub.
Each rule names its source.

## Who may use a member

A member the dump puts behind a security level or a capability that ordinary scripts never hold is refused.
The text is `The current thread cannot <verb> '<member>' (lacking capability <name>)`.
The verb is `read` or `write` for a property, `call` for a method and `access` for an event.

Ordinary scripts never hold `PluginOrOpenCloud`, `InternalTest`, `RemoteCommand` or `Assistant`.
The captures agree with the dump for every refused member they contain, among them writing `MeshPart.RenderFidelity`, reading and writing `StarterGui.VirtualCursorMode` and calling `Animator:StepAnimations`.
Members no capture contains follow the same rule by Inference, among them writing `Workspace.FallenPartsDestroyHeight`.
Roblox's own scripts and the command bar pass the check.

A callback follows the rule for both verbs, so setting or reading one a script may not use is refused (Inference: no capture contains one).
The refusal comes before any argument check.

Some properties have a value type the property database cannot hold.
`UNTYPED_PROPERTIES` in `rook-reflection/src/supplement.rs` names each with its value type and whether it is read-only, and the dump gives its security.
One a script may not use is refused like any other, `Path2D.SelectedControlPointData` and eight settings of `Studio` among them (Inference from their declared security).
One a script may use keeps its value in the Lua state: `Tween.TweenInfo` and `TextChatMessage.Timestamp`.
`GetPropertyChangedSignal` does not know them, and writing one fires no `Changed`.
A property the dump marks `NotScriptable` is `not a valid member`, `Instance.IsInSandbox` included.

The generated `rook-reflection/data/members.json` holds the capabilities.
Members newer than the pin are in `rook-reflection/src/supplement.rs`.

## Members that belong to Studio

Game scripts are refused these by the rule above, with the capability shown.
No capture contains them unless noted, so each line is Inference from the dump or Creator Hub.

| Class | Members | Capability |
| --- | --- | --- |
| GenerationService | `GetGenerationBalanceAsync`, `GetGenerationDetailsAsync`, `GetGenerationModelSchemaAsync`, `GetModelGenerationStatus`, `ListGenerationModelsAsync`, `LoadModelGenerationResultAsync`, `StartModelGenerationAsync` | `Assistant` |
| PluginDebugService | `DebugPluginAsync`, `DiscardPluginAsync`, `ReloadPluginAsync`, `SavePluginAsync` | `Assistant` |
| PluginService | `CreatePluginAsync`, `DeleteLocalPluginAsync`, `GetLocalPluginRevisionAsync`, `InstallCloudPluginAsync`, `ListBuiltInPluginsAsync`, `ListCloudPluginsAsync`, `ListLocalPluginsAsync`, `UninstallCloudPluginAsync` | `Assistant` |
| RemoteCommandService | `GetExecutingPlayer`, `GetReceivedUpdateSignal`, `GetStoppingSignal`, `SendUpdate` | `RemoteCommand` |
| ScriptDebuggerService | every method, and the callback `OnStopped` | `Plugin` |
| PlaceSettings | `GetActiveRollouts`, `GetRolloutState`, `SetRolloutState` | `PluginOrOpenCloud` |
| Studio | every setting but `LocalAssetsFolder`, which only refuses writes | `Plugin`, `RobloxScript` or `RobloxEngine` |

A game script gets `nil` from `GetService("PlaceSettings")` (measured, `studio-queue-3/creation`, `place_settings`).
Studio's text for `RemoteCommand` was measured on `UniqueIdLookupService:GetOrCreateUniqueIdRemoteCommand`.
`PackageLink.Creator`, `PackageAssetName` and `PermissionLevel` are `NotScriptable` in the dump, so they are not valid members.

The harness probes `plugin_debug`, `plugin_service`, `remote_commands`, `script_debugger` and `studio_settings` in `studio-queue-3/studio-only` read each refusal, and so do `place_settings` and `package_link` in `studio-queue-3/creation`.

## Instance.Capabilities

`Instance.Capabilities` holds a `SecurityCapabilities` value and starts empty (dump and Creator Hub).
It is cloned and saved with the instance, and setting an equal value fires no change.

`SecurityCapabilities.new(...)` takes `Enum.SecurityCapability` items, and `Add`, `Remove` and `Contains` take items or another set (Creator Hub).
`Add` and `Remove` return a new set.
`Contains` is true only when every given item is present.

Inference:

- `tostring` lists the item names by bit, joined by ` | ` (measured, see [SerializationService](serialization-service.md)).
- `SecurityCapabilities.fromCurrent()` returns every capability except `Plugin`, `LocalUser`, `WritePlayer`, `RobloxScript`, `RobloxEngine`, `InternalTest`, `PluginOrOpenCloud`, `Assistant` and `RemoteCommand`.
- A value of another type is refused with `Unable to assign property Capabilities. SecurityCapabilities expected, got <type>`.

Rook does not enforce the set.
Creator Hub ties enforcement to `Workspace.SandboxedInstanceMode` being `Experimental`, and every script in Rook runs as if it were off.

The queued harness probe `instance-services/sandbox_capabilities` covers the default, the printed form, refused writes, clones and change signals.
No probe covers `fromCurrent`.

## Studio-only members

Measured in Studio 0.751 Play, in two sessions (harness `out/relay-coverage/studio-queue-3`, set `studio-only`).

- A game script's `GetService` gives nil for `PluginDebugService`, `PluginService`, `ScriptDebuggerService` and `Studio`.
- `settings()` raises `The current thread cannot call 'settings' (lacking capability Plugin)`.
- Reading a method behind the Plugin capability gives a function, and calling it is refused.
- `StudioTestService:CanLeaveTest` and `LeaveTest` on the server raise `CanLeaveTest/LeaveTest: can only be called from the client DataModel of a running Studio test session`.
