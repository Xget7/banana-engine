# Platform services

The members come from Creator Hub (snapshot 2026-12-18) and the pinned 0.744 API dump.
The side, argument and state refusals below were measured in Studio 0.751 on 2026-12-24.
Ads, analytics, badges, captures, commerce, generation, groups, purchases, moderation, recommendations and social features need Roblox's servers or an account, and Rook has neither.
The code is `api/methods/web/platform.rs`.

## Order of checks

A call checks its arguments, then the side it may run on, then answers.
A side refusal has the text Studio gives for that member (`SIDE_TEXTS` in `api/methods/offline.rs`); a member without one raises the shared text in [services Rook cannot reach](offline-services.md).

## Members that raise the offline error

| Service | Server only | Client only | Either side |
|---|---|---|---|
| AdService | | `RegisterDisclosureButton`, `RegisterImpressionSource` | `GetCampaignEligibilityAsync` |
| BadgeService | | | `AwardBadge`, `AwardBadgeAsync` (on a client they return `false`), `CheckUserBadgesAsync`, `GetBadgeInfoAsync`, `GetUserBadgesAsync`, `IsDisabled` |
| CaptureService | | `CheckUploadCaptureStatusAsync` | |
| CommerceService | | | `GetCommerceProductInfoAsync`, `PromptCommerceProductPurchase`, `PromptRealWorldCommerceBrowser` |
| ExperienceNotificationService | | `CanPromptOptInAsync`, `PromptOptIn` | |
| GamePassService | | | `PlayerHasPass` |
| GenerationService | `GenerateMeshAsync` | `LoadGeneratedMeshAsync` | `GenerateModelAsync`, `SegmentMeshAsync` |
| GroupService | | | `GetAlliesAsync`, `GetEnemiesAsync`, `GetGroupInfoAsync`, `GetGroupsAsync`, `GetRolesInGroupAsync`, `PromptJoinAsync` |
| MarketplaceService | `GetUserSubscriptionDetailsAsync`, `GetUserSubscriptionPaymentHistoryAsync`, `PromptBulkPurchase`, `PromptRobuxTransferAsync` | `GetSubscriptionProductInfoAsync` | `GetDeveloperProductsAsync`, `GetProductInfo`, `GetProductInfoAsync`, `GetRobloxSubscriptionDetailsAsync`, `GetUserSubscriptionStatusAsync`, `GetUsersPriceLevelsAsync`, `OpenShop`, `PlayerOwnsBundle`, `PlayerOwnsBundleAsync`, `RankProductsAsync`, `RecommendTopProductsAsync` and the other `Prompt` methods |
| ModerationService | `CreateReviewableContentAsync` | | |
| OpenCloudService | `InvokeAsync` | | |
| PointsService | | | `AwardPoints`, `GetGamePointBalance`, `GetPointBalance` |
| PolicyService | `CanViewBrandProjectAsync` | | |
| TeleportService | `GetPlayerPlaceInstanceAsync`, `ReserveServer`, `ReserveServerAsync`, `TeleportAsync`, `TeleportPartyAsync`, `TeleportToPrivateServer` for a place id other than 0 | | `PromptExperienceDetailsAsync`, `Teleport`, `TeleportToPlaceInstance`, `TeleportToSpawnByName` for a place id other than 0 |
| RecommendationService | `GetRecommendationItemAsync`, `RegisterItemAsync`, `UpdateItemAsync` | | `GenerateItemListAsync`, `RemoveItemAsync` |
| SocialService | `PromptLinkSharing`, `PromptLinkSharingAsync` | | `CanSendCallInviteAsync`, `CanSendGameInviteAsync`, `GetEventRsvpStatusAsync`, `GetExperienceEventAsync`, `GetPartyAsync`, `GetUpcomingExperienceEventsAsync`, `PromptFeedbackSubmissionAsync`, `PromptGameInvite`, `PromptPhoneBook`, `PromptRsvpToEventAsync` |
| UserService | `GetUserFromGlobalUserIdAsync` | | |

A refused prompt fires none of its finished events.

Studio sent `RemoveItemAsync` with a table to Roblox and raised the web answer (`HTTP 400` or `403`); Rook raises the offline error.
Studio's server answered `HTTP 403 (Forbidden)` to `GetPlayerPlaceInstanceAsync` for user 0, which is Roblox's web answer; Rook raises the offline error.

`PointsService:GetAwardablePoints` returns 2147483647 on both sides (read in Studio 0.751 Play of an unpublished place).

## Members with an answer

| Member | Rook's answer | Source |
|---|---|---|
| `AdService:CreateAdRewardFromDevProductId` | An `AdReward` that holds nothing a script can read, equal to another for the same product, printed as Studio prints it | Creator Hub, Studio |
| `CommerceService:UserEligibleForRealWorldCommerceAsync` | Raises `UserEligibleForRealWorldCommerceAsync is not enabled` | Studio, on a server |
| `MLService:CreateSessionAsync` | Raises `MLService is not enabled` | Studio |
| `CommerceService:GetCommerceProductInfoAsync` with a table or an object | Raises `Invalid commerceProductId` | Studio |
| `CaptureService:CheckUploadCaptureStatusAsync` on the server | Raises `CheckUploadCaptureStatusAsync: Unexpected status code` | Studio, measured with an empty token |
| `CaptureService:StartVideoCaptureAsync` on the server | Never returns | Studio |
| `CaptureService:TakeScreenshotCaptureAsync` on the server | Returns, and the callback never runs | Studio |
| `TeleportService` with place id 0 | On a client, or for the methods a server cannot use it with, the text Studio raises; on the server `Teleport` and `TeleportToSpawnByName` return, and `ReserveServer` gives a new code and an empty private server id | Studio |
| `SocialService:CanSendCallInviteAsync`, `CanSendGameInviteAsync`, `PromptGameInvite` | A client may name only the local player, or any Player for the prompt; a server cannot ask `CanSendGameInviteAsync`, and `PromptGameInvite` refuses a non-Player there too | Studio |
| `AdService:GetAdAvailabilityNowAsync` | On a client, `AdAvailabilityResult` is `NoFill` | Inference: the item for no ad to show |
| `AdService:ShowRewardedVideoAdAsync` | On the server, `ShowAdResult.AdNotReady` | Inference from the item's description |
| `AnalyticsService:GetPlayerSegmentsAsync` | On the server, `HasData` is false and every segment is `Unknown` | Creator Hub |
| `BadgeService:IsLegal` | `true` | Creator Hub |
| `BadgeService:UserHasBadge`, `MarketplaceService:PlayerOwnsAssetAsync` | The same answer as `UserHasBadgeAsync` and `PlayerOwnsAsset` ([web endpoints](../../design/web-endpoints.md)) | Deprecated and renamed spellings |
| `CaptureService:ReadCapturesFromGalleryAsync` | `NeedPermission`, and nil after it on a client | Creator Hub, Studio |
| `CaptureService:StartUploadCaptureAsync`, `UploadCaptureAsync` | On a client, `NeedPermission` and nil | Creator Hub: the player has granted no permission |
| `CaptureService:StartVideoCaptureAsync` | On a client, `VideoCaptureStartedResult.NoDeviceSupport` | Inference |
| `CaptureService:TakeScreenshotCaptureAsync` | On a client, see [screenshots](#screenshots) | Studio, Rook |
| `OpenCloudService:GetApiV1` | Raises `API is not enabled` | Creator Hub |
| `SocialService:GetPlayersByPartyId` | On the server, the connected players whose `PartyId` is the given text, and nobody for an empty text | Creator Hub, Studio |

`CaptureScreenshot`, `PromptCaptureGalleryPermissionAsync`, `PromptSaveCapturesToGallery` and `PromptShareCapture` raise `<Class>:<method> needs Roblox's screen capture, which Rook does not have` on a client.
On a server `StopVideoCapture` returns.

## Screenshots

A host with a renderer opts in with `Runtime::set_screen_capture`, takes the requests with `take_capture_requests` and answers each with `deliver_capture`.
Only the native window opts in, for the local player's client.
The web build, headless runs and servers do not.

The render thread waits for the GPU to return the pixels, which can delay the next frame.
If one batch requests screenshots both with and without the screen GUI, the renderer draws the scene twice for that batch.

With a frame read back from the renderer, the callback gets `ScreenshotCaptureResult.Success` and a `ScreenshotCapture`, as Studio 0.751 does (set `services-side`).
It gets `NoDeviceSupport` and nil with no host, after a failed readback, and for a frame whose pixels do not fill its size or that is larger than 7680 by 4320 pixels or 8192 on a side.

Scripts run before the window opts in, so a call before the client's first frame waits for it: opting in passes the request on, and a host that has not by then refuses it on that frame.

Studio succeeds with no `captureParams`, `{}`, an unknown field, `UICaptureMode = "All"`, `UICaptureMode = Enum.Material.Grass` and `UICaptureMode = Enum.UICaptureMode.All` (set `be152-params-1226`), so Rook takes every table.
Inference: only the enum item `UICaptureMode.All` includes screen GUI; anything else, the text `"All"` too, is not coerced and leaves it out.

The capture's `CaptureTime` is the `DateTime` of delivery.
Studio refuses a write with `Unable to assign property CaptureTime. Property is read only` and a read of `FilePathString` for lack of the `RobloxScript` capability.
Creator Hub (snapshot 2026-12-18) lists `CaptureTime` as `ReadWrite`; Rook follows Studio.

The frame has the window's size and never the cursor.
`UICaptureMode.All` includes the screen GUI (`PlayerGui` and `CoreGui`); every other value leaves it out, and world GUI stays in every mode.
Studio succeeds for all three (set `be152-time-1226`); what its frames hold is unmeasured.
No script member reads the pixels, so Rook drops them once checked: nothing writes them to disk, a gallery or the network.
A capture nothing refers to is destroyed.

## Handlers a script can bind

`MarketplaceService:BindReceiptHandler` returns a connection.
Only a server can bind one.
It refuses a second handler for the same receipt type and product, a second one without a filter for the same type, and a filter for the two Robux transfer types, with Studio's texts.
A handler with a filter and one without can both be bound, and `Disconnect` frees the place.
No receipt ever arrives, so no handler runs.

`ModerationService:BindReviewableContentEventProcessor` returns a connection on the server, and no event ever arrives.
`CreateReviewableContentKey` always raises `Unsupported content format`, because no capture exists.

## Calls that are dropped

These check their arguments and side, return nothing and send nothing.
Runs count them under "Accepted but ignored".

- `AnalyticsService` `Log` and `Fire` methods, on both sides.
- `RecommendationService:LogActionEvent`, `LogImpressionEvent` and `LogPreferenceEvent`, on a client only: Creator Hub says they have no effect in Studio. The first two refuse an item id that is not a UUID.
- `AdService:RegisterAdOpportunityAsync` on a client, `UnregisterAdOpportunity` and `ShowVideoAd`.
- `CaptureService:StopVideoCapture`.
- `SocialService:HideSelfView` and `ShowSelfView`.

Roblox's own scripts get nil from every member in the offline and dropped lists.

## Ownership lookups

Measured in Studio 0.751.0.7511598, unpublished place, set `be010-ownership`, two Play sessions.

`UserHasBadgeAsync` and `UserHasBadge` on a client answer only about the local player, and any other id raises `UserHasBadgeAsync: can only query local player`.
On a server, user 0 raises `UserHasBadgeAsync: User is invalid or does not exist.` and user -1 returns `false`.
Studio raises the same text for user 9007199254740991, an invented id.
Without a `badges` endpoint, Rook cannot verify a positive id that is no player of the session, including one who left, and both methods raise `UserHasBadgeAsync: offline badge lookup unavailable for a user outside the session`.
This differs from Studio on purpose: Rook claims neither that the user is invalid nor that they lack the badge.
A script that calls either method without `pcall` for a user who has left stops at that line.
`PlayerOwnsAsset` and `PlayerOwnsAssetAsync` with asset 0 raise `MarketplaceService:PlayerOwnsAsset() second argument is not a valid assetId (supplied assetId was less than 0)`.
What either answers for a real asset is unmeasured.
Without an `inventory` endpoint, both and `UserOwnsGamePassAsync` answer `false` for every id they accept, a user outside the session included.
That `false` grants nothing and is not a lookup: the unavailable error above covers badges only.

## Chat permission and policy lookups

[Roblox](https://create.roblox.com/docs/reference/engine/classes/TextChatService) checks communication permissions for a player, a pair and direct chat separately.
Rook simulates these decisions per session without a player prompt.
Local Play, in a window or in the browser, and `xtask run-headless --join` grant the sole simulated player chat with itself.
A replay of a Studio probe lets all of its players chat with each other, as Studio's local test does.
The host supplies `Options.chat_permissions` to both sides.
Players outside its group map cannot chat.
Only players in the same simulated group can exchange messages.
Direct chat also requires a requester-to-recipient grant.
These grants do not verify Roblox account settings, age or policy and do not filter text.
Use only for local simulation.
Without a permission map, chat lookups raise.
Policy lookups remain unavailable.

| Members | Error |
|---|---|
| `CanUserChatAsync`, `CanUsersChatAsync`, on `TextChatService` and `Chat` | `<method>: offline chat permission lookup unavailable` |
| `PolicyService:GetPolicyInfoForPlayerAsync` | `GetPolicyInfoForPlayerAsync: offline policy lookup unavailable` |

The argument, side and player checks run first, and their errors keep their own text:

| Refusal | Text |
|---|---|
| A chat user who is no player of the server | `<method>: the user is not in this server` |
| A client's `CanUserChatAsync` about another user | `<method>: can only query local player` |
| A client's `CanUsersChatAsync` | `<Class>:<method> can only be called on the server` |
| Policy for an instance that is not a `Player` | `Instance was not a player` |
| A client's policy lookup for another `Player` | `This method cannot be called on the client for a non-local player` |

A script that calls any of these without `pcall` stops at that line.
A script that treats a failed call as "not allowed" turns the feature off: Roblox's own [legacy chat](../gui/chat.md#the-legacy-chat) does.
The `lookup unavailable` texts are Rook's own wording and differ from Studio on purpose.
The other refusals follow the Creator Hub (snapshot 2026-12-18) and are not measured in Studio; their chat texts are Rook's too.
A saved `Player` who has left raises `lookup unavailable` for policy and `not in this server` for chat.
What Studio answers there, and during `PlayerRemoving`, is unmeasured.

`PolicyService:GetPolicyInfoForPlayerAsync` refuses a `newproxy()` value with `Argument 1 is invalid: expected 'Instance' instance type` (rows `BE-410`), and a number with `Unable to cast value to Object` (Studio 0.751.0.7511605).
`CanUsersChatAsync`, on `TextChatService` and `Chat`, checks the second user before the first.
When both are invalid the error is the second one's, so with no argument it raises `Argument 2 missing or nil`.
Studio 0.751.0.7511598 named the first one in the same call (sets `joints-sweep12` and `sweep-13`), and Rook follows the newer capture.
`TextChatService` casts each to `User` and `Chat` to `int64` (measured, server and client, Studio 0.751.0.7511605, `close91/policy93/control`).

## Privileged members and service parents

Measured in Studio 0.751.0.7511598, unpublished place, set `be010-access`, two Play sessions.

`HttpRbxApiService:RequestLimitedAsync` is not refused by capability, and with no argument it raises `Argument 1 missing or nil`; what a real call answers is unmeasured, and Rook raises that it is not implemented.
`RunService:IsEdit` is refused to a game script by capability.
Assigning the `Parent` of `BadgeService`, `DataStoreService`, `HttpService`, `Lighting`, `MarketplaceService`, `MessagingService`, `ReplicatedStorage`, `ServerScriptService`, `ServerStorage`, `SoundService` or `Teams` raises `Cannot change Parent of type` and the class.
`CollectionService`, `Debris`, `MemoryStoreService`, `Players`, `RunService`, `StarterGui`, `TweenService` and `Workspace` raise the locked-Parent error, and other services are unmeasured.

## ConfigService

`GetConfigAsync`, `GetConfigForPlayerAsync` and the snapshots are a local simulation for one server, and a client is refused with `ConfigService is only available in the game server.`
It starts with no published values, a script adds them with `SetTestingValue`, and nothing is read from or sent to Roblox.
Studio 0.751 in an unpublished place did not return from `GetConfigForPlayerAsync` and gave no snapshot (set `hosted`, rows `BE-158` and `BE-159`).
Rook returns one.

## HTTP secrets, streams and requests

Measured on a server and a client with `HttpEnabled` off, in two equal Studio sessions: `studio-queue-25/http-secrets` and `studio-queue-25/http-streams`.

`HttpService:GetSecret` raises `Can't find secret with given key` for any value but nil, on either side.
Rook has no secrets store.

`CreateWebStreamClient` checks the options, then the URL, then permission.
SSE and RawStream take `http` and `https` and refuse a private address.
WebSocket takes `ws` and `wss`, private addresses and `HttpEnabled` off included.
Both return a `WebStreamClient` in `Connecting`.
Rook opens no socket: the client then fires `Error` with status 400 and `Closed`, as Studio does for a port nothing listens on, and `Send` and `Close` return.
Studio may open one for a server that answers; Rook does not.

`RequestAsync` shares the option and private address checks.
It refuses permission as `GetAsync` and `PostAsync` do: `Http requests can only be executed by game server` on a client, and `HTTP requests are not enabled. Enable via Experience Settings` on a server.
Unmeasured, so Inference: private addresses other than `127.0.0.1`, header values that are numbers, and a `Body` with no `Method`.

## Members scripts cannot reach

`GenerationService` has seven methods behind the `Assistant` capability, and [member access](member-access.md) refuses them.
`AdPortal.PortalInvalidReason` is `NotScriptable` in the dump, so it is not a valid member.
`Capture`, `MLSession`, `OpenCloudApiV1`, `TextFilterTranslatedResult` and `WebStreamClient` cannot be created.
`TextService:FilterAndTranslateStringAsync(text, fromUserId, targetLocales, textContext)` returns a `TextFilterTranslatedResult`; nothing in Rook returns the others.
Its `SourceText` is the text as `FilterStringAsync` would filter it: unchanged offline, or the `textfilter` endpoint's answer when one is configured (see [web endpoints](../../design/web-endpoints.md)).
Only a server can call it.
With no endpoint, `SourceLanguage` is `en-us` and there is no translation, as in Studio with an unpublished place.
With an endpoint, `GetTranslationForLocale(locale)` and `GetTranslations()` give that same text for each requested locale (Inference).
`Capture.CaptureTime` is a read-only `DateTime` in the 0.744 dump, a type the pinned property table drops, so `rook-reflection`'s supplement adds it.
A script cannot make a `Capture`, `ScreenshotCapture` or `VideoCapture` (measured, set `capture-trust`), so only a [screenshot](#screenshots) gives one to read it from.
`IntegrityService` is newer than the dump too: `GetService` answers it under the name `Instance` (measured).
Its one member Rook has is the `EvaluatePlayerDeviceTrust` callback (measured, set `capture-trust`): a server script can assign it any value and cannot read it, a client assignment fails with `EvaluatePlayerDeviceTrust can only be assigned on the server`, and nothing in Rook calls it.

## Not measured

- What `CanSendCallInviteAsync` answers on a server: Studio's session ends during the call.
- The offline texts: Studio reaches Roblox for those calls.
- The message `Error` carries, and whether `Close` fires `Closed` on an open stream.
- Whether `RegisterAdOpportunityAsync` raises for an instance that is not a GuiButton.
- What Studio answers to an ownership lookup when Roblox cannot be reached: Creator Hub says a failed query throws.
  Rook raises when a configured endpoint does not answer, and without one answers as under [ownership lookups](#ownership-lookups).
