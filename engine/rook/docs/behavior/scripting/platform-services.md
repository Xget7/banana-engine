# Platform services

Written on 2026-12-22 from Creator Hub (snapshot 2026-12-18), the pinned 0.744 API dump and offline tests.
No Studio session has measured these members.
Ads, analytics, badges, captures, commerce, generation, groups, purchases, moderation, recommendations and social features need Roblox's servers or an account, and Rook has neither.
The code is `api/methods/web/platform.rs`.

## Order of checks

A call checks its arguments, then the side it may run on, then answers.
The side and offline texts are the shared ones in [services Rook cannot reach](offline-services.md).
A side comes only from a Creator Hub page that names it.
A member whose page names no side is accepted on both.

## Members that raise the offline error

| Service | Server only | Client only | Either side |
|---|---|---|---|
| AdService | | `RegisterDisclosureButton`, `RegisterImpressionSource` | `GetCampaignEligibilityAsync` |
| BadgeService | `AwardBadge`, `AwardBadgeAsync` | | `CheckUserBadgesAsync`, `GetBadgeInfoAsync`, `GetUserBadgesAsync`, `IsDisabled` |
| CaptureService | | `CheckUploadCaptureStatusAsync` | |
| CommerceService | | | `GetCommerceProductInfoAsync`, `PromptCommerceProductPurchase`, `PromptRealWorldCommerceBrowser`, `UserEligibleForRealWorldCommerceAsync` |
| ExperienceNotificationService | | `CanPromptOptInAsync`, `PromptOptIn` | |
| GamePassService | | | `PlayerHasPass` |
| GenerationService | `GenerateMeshAsync` | `LoadGeneratedMeshAsync` | `GenerateModelAsync`, `SegmentMeshAsync` |
| GroupService | | | `GetAlliesAsync`, `GetEnemiesAsync`, `GetGroupInfoAsync`, `GetGroupsAsync`, `GetRolesInGroupAsync`, `PromptJoinAsync` |
| MLService | | | `CreateSessionAsync` |
| MarketplaceService | `GetUserSubscriptionDetailsAsync`, `GetUserSubscriptionPaymentHistoryAsync`, `PromptBulkPurchase`, `PromptRobuxTransferAsync` | `GetSubscriptionProductInfoAsync` | `GetDeveloperProductsAsync`, `GetProductInfo`, `GetProductInfoAsync`, `GetRobloxSubscriptionDetailsAsync`, `GetUserSubscriptionStatusAsync`, `GetUsersPriceLevelsAsync`, `OpenShop`, `PlayerOwnsBundle`, `PlayerOwnsBundleAsync`, `RankProductsAsync`, `RecommendTopProductsAsync` and the other `Prompt` methods |
| ModerationService | `CreateReviewableContentAsync` | | |
| OpenCloudService | `InvokeAsync` | | |
| PointsService | | | `AwardPoints`, `GetAwardablePoints`, `GetGamePointBalance`, `GetPointBalance` |
| PolicyService | `CanViewBrandProjectAsync` | | |
| RecommendationService | `GetRecommendationItemAsync`, `RegisterItemAsync`, `UpdateItemAsync` | | `GenerateItemListAsync`, `RemoveItemAsync` |
| SocialService | `PromptLinkSharing`, `PromptLinkSharingAsync` | | `CanSendCallInviteAsync`, `CanSendGameInviteAsync`, `GetEventRsvpStatusAsync`, `GetExperienceEventAsync`, `GetPartyAsync`, `GetUpcomingExperienceEventsAsync`, `PromptFeedbackSubmissionAsync`, `PromptGameInvite`, `PromptPhoneBook`, `PromptRsvpToEventAsync` |
| UserService | `GetUserFromGlobalUserIdAsync` | | |

A refused prompt fires none of its finished events.

## Members with an answer

| Member | Rook's answer | Source |
|---|---|---|
| `AdService:CreateAdRewardFromDevProductId` | An `AdReward` that holds nothing a script can read, equal to another for the same product | Creator Hub, Studio |
| `AdService:GetAdAvailabilityNowAsync` | On a client, `AdAvailabilityResult` is `NoFill` | Inference: the item for no ad to show |
| `AdService:ShowRewardedVideoAdAsync` | On the server, `ShowAdResult.AdNotReady` | Inference from the item's description |
| `AnalyticsService:GetPlayerSegmentsAsync` | On the server, `HasData` is false and every segment is `Unknown` | Creator Hub |
| `BadgeService:IsLegal` | `true` | Creator Hub |
| `BadgeService:UserHasBadge`, `MarketplaceService:PlayerOwnsAssetAsync` | The same answer as `UserHasBadgeAsync` and `PlayerOwnsAsset` ([web endpoints](../../design/web-endpoints.md)) | Deprecated and renamed spellings |
| `CaptureService:ReadCapturesFromGalleryAsync`, `StartUploadCaptureAsync`, `UploadCaptureAsync` | On a client, `NeedPermission` and nil | Creator Hub: the player has granted no permission |
| `CaptureService:StartVideoCaptureAsync` | On a client, `VideoCaptureStartedResult.NoDeviceSupport` | Inference |
| `CaptureService:TakeScreenshotCaptureAsync` | On a client, the callback gets `ScreenshotCaptureResult.NoDeviceSupport` and nil | Inference |
| `OpenCloudService:GetApiV1` | Raises `API is not enabled` | Creator Hub |
| `SocialService:GetPlayersByPartyId` | On the server, the connected players whose `PartyId` is the given text, and nobody for an empty text | Creator Hub, Studio |

`CaptureScreenshot`, `PromptCaptureGalleryPermissionAsync`, `PromptSaveCapturesToGallery` and `PromptShareCapture` raise `<Class>:<method> needs Roblox's screen capture, which Rook does not have` on a client.

## Handlers a script can bind

`MarketplaceService:BindReceiptHandler` returns a connection.
Creator Hub refuses a second handler for the same receipt type and product, and a second one without a filter for the same type.
A handler with a filter and one without can both be bound, and `Disconnect` frees the place.
A filter is refused for the two Robux transfer types.
The texts of these refusals are Rook's own.
No receipt ever arrives, so no handler runs.

`ModerationService:BindReviewableContentEventProcessor` returns a connection on the server, and no event ever arrives.
`CreateReviewableContentKey` always raises that the content is not a capture, because no capture exists.

## Calls that are dropped

These check their arguments and side, return nothing and send nothing.
Runs count them under "Accepted but ignored".

- `AnalyticsService` `Log` methods, on the server only: Creator Hub says events come only from the server and only in published games.
- `AnalyticsService` `Fire` methods.
- `RecommendationService:LogActionEvent`, `LogImpressionEvent` and `LogPreferenceEvent`, on a client only: Creator Hub says they have no effect in Studio.
- `AdService:RegisterAdOpportunityAsync` on a client, `UnregisterAdOpportunity` and `ShowVideoAd`.
- `CaptureService:StopVideoCapture` on a client.
- `SocialService:HideSelfView` and `ShowSelfView`.

Roblox's own scripts get nil from every member in the offline and dropped lists.

## HTTP secrets, streams and requests

Measured on a server and a client with `HttpEnabled` off, in two equal Studio sessions: `studio-queue-25/http-secrets` and `studio-queue-25/http-streams`.

`HttpService:GetSecret` raises `Can't find secret with given key` for any value but nil, on either side.
Rook has no secrets store.

`CreateWebStreamClient` checks the options, then the URL, then permission.
SSE and RawStream take `http` and `https` and refuse a private address.
WebSocket takes `ws` and `wss`, private addresses and `HttpEnabled` off included.
Studio returns a `WebStreamClient` there; Rook raises that the method is not implemented (BE-193).

`RequestAsync` shares the option and private address checks.
Rook's text for its refusal of permission, and for `GetAsync` and `PostAsync`, is unmeasured.

Unmeasured, so Inference: private addresses other than `127.0.0.1`, header values that are numbers, and a `Body` with no `Method`.

## Members scripts cannot reach

`GenerationService` has seven methods behind the `Assistant` capability, and [member access](member-access.md) refuses them.
`AdPortal.PortalInvalidReason` is `NotScriptable` in the dump, so it is not a valid member.
`Capture`, `MLSession`, `OpenCloudApiV1`, `TextFilterTranslatedResult` and `WebStreamClient` cannot be created.
`TextService:FilterAndTranslateStringAsync(text, fromUserId, targetLocales, textContext)` returns a `TextFilterTranslatedResult`; nothing in Rook returns the others.
Its `SourceText` is the text as `FilterStringAsync` would filter it: unchanged offline, or the `textfilter` endpoint's answer when one is configured (see [web endpoints](../../design/web-endpoints.md)).
Rook has no translator, so `GetTranslationForLocale(locale)` and `GetTranslations()` give that same text for each requested locale, and `GetTranslationForLocale` is nil for any other.
Argument errors, the nil for an unrequested locale and the offline pass-through are Inference; none of this is compared with Studio.
`Capture.CaptureTime` is newer than the dump and is missing.
`IntegrityService` is newer than the dump too: `GetService` answers it under the name `Instance`, with no members (measured).

## Not measured

- The texts of the side, offline, duplicate handler and filter refusals.
- Whether `BindReceiptHandler` is refused on a client.
- Whether `RegisterAdOpportunityAsync` raises for an instance that is not a GuiButton.
- Whether `UserHasBadge` and `PlayerOwnsAssetAsync` should raise offline: Creator Hub says a failed query throws, and Rook answers `false`.
