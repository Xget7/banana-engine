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

Three `Instance` properties are exceptions to DataModel parity (Studio is not measured for them):
`IsInSandbox` and `PredictionMode` are `not a valid member` in Rook, and `Capabilities` holds its value but is enforced only as [Sandboxed scripts](#sandboxed-scripts) lists.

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

Game scripts cannot reach `Studio.LocalAssetsFolder`: `settings()` is refused (measured, `studio-queue-25/http-secrets`), and its value is unmeasured (BE-259).
A game script gets `nil` from `GetService("PlaceSettings")` (measured, `studio-queue-3/creation`, `place_settings`).
Studio's text for `RemoteCommand` was measured on `UniqueIdLookupService:GetOrCreateUniqueIdRemoteCommand`.
`PackageLink.Creator`, `PackageAssetName` and `PermissionLevel` are `NotScriptable` in the dump, so they are not valid members.

The harness probes `plugin_debug`, `plugin_service`, `remote_commands`, `script_debugger` and `studio_settings` in `studio-queue-3/studio-only` read each refusal, and so do `place_settings` and `package_link` in `studio-queue-3/creation`.

`GetService` and `FindService` answer by name (measured in Studio 0.751 Play, probes `members-getservice` and `members-getservice-names`):
a name the engine knows that is not a service answers `nil`, and any other raises `'<name>' is not a valid Service name`.
Known names include classes, abstract and creatable, members, enums, enum items, parameter names and value type names, by exact case (the last two measured with probe `members-getservice-params`).
Rook takes these from its API data.
`PlayerDataRecord` and `PlayerDataRecordConfig` are in that data and unknown to Studio 0.751, so they raise.
`GetService("Player")` and `GetService("AuroraScript")` raise the errors `Instance.new` gives for them, and `FindService` answers `nil`.
Studio also answers `nil` for `number` and `nil`, which the API data does not name; Rook raises.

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

Rook enforces the set only for the calls listed under [Sandboxed scripts](#sandboxed-scripts).

The queued harness probe `instance-services/sandbox_capabilities` covers the default, the printed form, refused writes, clones and change signals.
No probe covers `fromCurrent`.

## Sandboxed scripts

Rook refuses a short list of grave calls to a sandboxed script.
It is not Roblox's capability system.
No Studio capture covers any rule or error text in this section, so all of it is Inference unless it cites Creator Hub.

A Script, LocalScript or ModuleScript is sandboxed when it or any ancestor has `Sandboxed` set to true as it starts, or as a module is first required.
Its granted set is its own `Capabilities` intersected with the `Capabilities` of every sandboxed ancestor.
Rook decides this once for the script's environment, so later changes to the tree or the properties do not widen it.

Creator Hub says Roblox enforces sandboxes only when `Workspace.SandboxedInstanceMode` is `Experimental`.
Rook enforces them whatever that property says, which is stricter than Roblox.

A call without its capability raises `The current thread cannot call '<Name>' (lacking capability <Capability>)`.

| Capability | Refused |
| --- | --- |
| `Network` | HttpService `GetAsync`, `PostAsync`, `RequestAsync`, `GetSecret`, `CreateWebStreamClient` and `RequestInternal`, and the HTTP methods of HttpRbxApiService, OpenCloudService and `game` |
| `DataStore` | DataStoreService methods that return or list stores, every method of the data stores and memory stores, the MemoryStoreService getters and the legacy `Player` save and load methods |
| `ServerCommunication` | MessagingService `PublishAsync` and `SubscribeAsync` |
| `Teleport` | TeleportService `Teleport*` and `ReserveServer*` |
| `Monetization` | MarketplaceService `Prompt*` and `Perform*`, `BindReceiptHandler`, `PrepareCollectiblesPurchase`, `RedeemGamePassFreeTrial`, writing `ProcessReceipt` and the AvatarCreationService purchase prompts |
| `PromptExternalPurchase` | MarketplaceService `PromptThirdPartyPurchase` and the CommerceService purchase calls |
| `Consequences` | `Player:Kick`, `Players:BanAsync` and `Players:UnbanAsync` |
| `LoadUnownedAsset` | `require` with a number, InsertService and AssetService calls that load an asset, and `game:GetObjects` |
| `LoadString` | `loadstring` |
| `CapabilityControl` | writing `Sandboxed` or `Capabilities`, with the verb `write` |

`AssetRequire` is the same bit as `LoadUnownedAsset`.
`getfenv` and `setfenv` are refused whatever is granted, with `The current thread cannot call '<name>' - the target uses APIs not available in the current sandbox`.
Everything else works as before, among it players, PlayerGui, characters, workspace, remotes, GUI and sounds.
HttpService `JSONEncode`, `JSONDecode`, `GenerateGUID` and `UrlEncode` stay allowed.

### Whose call it is

The identity is that of the nearest script function on the stack.
A module that is not itself sandboxed keeps its own identity when a sandboxed script requires it.
A chunk `loadstring` compiles for a sandboxed script takes that script's identity.
A thread made by `task.spawn`, `task.defer` or `task.delay` also remembers the identity of the code that made it, which applies when no script function is on its stack.

With no script function and no remembered identity, the call is refused if any sandboxed script has started in that DataModel.
This also refuses an ordinary script that connects `player.Kick` to an event or wraps an engine method in `coroutine.wrap`.

### Code that leaves a sandbox

Rook marks code that is cloned or moved out of a sandbox, which Roblox does not do.
When a subtree holding a script leaves a sandboxed ancestor, or is cloned from under one, its top instance gets `Sandboxed` set to true and `Capabilities` set to what it could use there.
The same applies to the engine's copies, such as StarterGui into PlayerGui.
The mark is saved, replicated and cloned like any property, so a script restarted or run on a client stays sandboxed.
A game instance that holds scripts and passes through a sandboxed container keeps the mark too.

### Not enforced

Sandbox the root of an untrusted model, not single scripts in it.
An unmarked script or module beside a marked one is ordinary, and the marked one may clone, enable or require it.

- `AccessOutsideWrite`, so a sandboxed script may read, change and destroy anything outside its model.
- `RemoteEvent` and remotes, so a sandboxed script may call the game's remote handlers, which run as the game's own code.
- Every other capability, among them `CreateInstances`, `ScriptGlobals`, `Basic`, `UI`, `Audio`, `RunClientScript` and `RunServerScript`.
- Destroying or unparenting a `Player`, which `Consequences` does not cover here.
- Publishing calls such as AssetService `CreateAssetAsync`, `CreatePlaceAsync` and `SavePlaceAsync`.
- An ordinary script calling a function a sandboxed script gave it, such as `player.Kick` set as a `BindableFunction.OnInvoke`, which then runs as the ordinary script.
- CPU time, memory and lag.

## Studio-only members

Measured in Studio 0.751 Play, in two sessions (harness `out/relay-coverage/studio-queue-3`, set `studio-only`).

- A game script's `GetService` gives nil for `PluginDebugService`, `PluginService`, `ScriptDebuggerService` and `Studio`.
- `settings()` raises `The current thread cannot call 'settings' (lacking capability Plugin)`.
- Reading a method behind the Plugin capability gives a function, and calling it is refused.
- `StudioTestService:CanLeaveTest` and `LeaveTest` on the server raise `CanLeaveTest/LeaveTest: can only be called from the client DataModel of a running Studio test session`.
