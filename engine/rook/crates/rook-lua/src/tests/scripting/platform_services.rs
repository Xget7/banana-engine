use super::backends::run_as;
use crate::CaptureFrame;
use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_types::Value;

const OFFLINE: &str = "requires Roblox web services and is not available offline";
const NO_CAPTURE: &str = "needs Roblox's screen capture, which Rook does not have";

type Calls = [(
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
)];

const WEB: &Calls = &[
    (
        "AdService",
        "",
        &[("GetCampaignEligibilityAsync", "'campaign', player")],
    ),
    (
        "AdService",
        "client",
        &[
            (
                "RegisterDisclosureButton",
                "Instance.new('TextButton'), 'a'",
            ),
            ("RegisterImpressionSource", "Instance.new('Part'), 'a'"),
        ],
    ),
    (
        "BadgeService",
        "server",
        &[("AwardBadgeAsync", "1, 2"), ("AwardBadge", "1, 2")],
    ),
    (
        "BadgeService",
        "",
        &[
            ("GetBadgeInfoAsync", "2"),
            ("GetUserBadgesAsync", "1, { 2 }"),
            ("CheckUserBadgesAsync", "1, { 2 }"),
            ("IsDisabled", "2"),
        ],
    ),
    (
        "CaptureService",
        "client",
        &[("CheckUploadCaptureStatusAsync", "'token'")],
    ),
    (
        "CommerceService",
        "",
        &[
            ("GetCommerceProductInfoAsync", "'a'"),
            ("PromptCommerceProductPurchase", "player, 'a'"),
            ("PromptRealWorldCommerceBrowser", "player, 'a'"),
        ],
    ),
    (
        "ExperienceNotificationService",
        "client",
        &[("CanPromptOptInAsync", ""), ("PromptOptIn", "")],
    ),
    ("GamePassService", "", &[("PlayerHasPass", "player, 1")]),
    (
        "GenerationService",
        "server",
        &[("GenerateMeshAsync", "{ Prompt = 'a' }, player, {}")],
    ),
    (
        "GenerationService",
        "client",
        &[("LoadGeneratedMeshAsync", "'a'")],
    ),
    (
        "GenerationService",
        "",
        &[
            (
                "GenerateModelAsync",
                "{ TextPrompt = 'a' }, { PredefinedSchema = 'Body1' }",
            ),
            (
                "SegmentMeshAsync",
                "Instance.new('MeshPart'), { PredefinedSchema = 'Car5' }",
            ),
        ],
    ),
    (
        "GroupService",
        "",
        &[
            ("GetAlliesAsync", "1"),
            ("GetEnemiesAsync", "1"),
            ("GetGroupInfoAsync", "1"),
            ("GetGroupsAsync", "1"),
            ("GetRolesInGroupAsync", "1, 1"),
            ("PromptJoinAsync", "1"),
        ],
    ),
    (
        "MarketplaceService",
        "",
        &[
            ("GetDeveloperProductsAsync", ""),
            ("GetProductInfo", "1"),
            ("GetProductInfoAsync", "1, Enum.InfoType.Product"),
            ("GetRobloxSubscriptionDetailsAsync", "player"),
            ("GetUserSubscriptionStatusAsync", "player, 'EXP-1'"),
            ("GetUsersPriceLevelsAsync", "{ 1 }"),
            ("OpenShop", "player"),
            ("PlayerOwnsBundle", "player, 1"),
            ("PlayerOwnsBundleAsync", "player, 1"),
            ("PromptBundlePurchase", "player, 1"),
            ("PromptCancelSubscription", "player, 'EXP-1'"),
            ("PromptGamePassPurchase", "player, 1"),
            ("PromptPremiumPurchase", "player"),
            ("PromptProductPurchase", "player, 1"),
            ("PromptPurchase", "player, 1"),
            ("PromptRobloxSubscriptionPurchase", "player"),
            ("PromptSubscriptionPurchase", "player, 'EXP-1'"),
            ("PromptVIPServerPurchase", "player"),
            (
                "RankProductsAsync",
                "{ { InfoType = Enum.InfoType.Product, Id = 1 } }",
            ),
            ("RecommendTopProductsAsync", "{ Enum.InfoType.Product }"),
        ],
    ),
    (
        "MarketplaceService",
        "client",
        &[("GetSubscriptionProductInfoAsync", "'EXP-1'")],
    ),
    (
        "MarketplaceService",
        "server",
        &[
            ("GetUserSubscriptionDetailsAsync", "player, 'EXP-1'"),
            ("GetUserSubscriptionPaymentHistoryAsync", "player, 'EXP-1'"),
            ("PromptBulkPurchase", "player, {}, {}"),
            ("PromptRobuxTransferAsync", "player, 2, 5"),
        ],
    ),
    (
        "ModerationService",
        "server",
        &[("CreateReviewableContentAsync", "{ Content = {} }")],
    ),
    (
        "OpenCloudService",
        "server",
        &[("InvokeAsync", "'v2', 'Method', { a = 1 }")],
    ),
    (
        "PointsService",
        "",
        &[
            ("AwardPoints", "1, 5"),
            ("GetGamePointBalance", "1"),
            ("GetPointBalance", "1"),
        ],
    ),
    (
        "PolicyService",
        "server",
        &[("CanViewBrandProjectAsync", "player, 'a'")],
    ),
    (
        "RecommendationService",
        "",
        &[
            ("GenerateItemListAsync", "{ ConfigName = 'a' }"),
            ("RemoveItemAsync", "'a'"),
        ],
    ),
    (
        "RecommendationService",
        "server",
        &[
            ("GetRecommendationItemAsync", "'a'"),
            ("RegisterItemAsync", "player, { ReferenceId = 'a' }"),
            ("UpdateItemAsync", "{ ItemId = 'a' }"),
        ],
    ),
    (
        "SocialService",
        "",
        &[
            ("CanSendCallInviteAsync", "player"),
            ("GetEventRsvpStatusAsync", "'1'"),
            ("GetExperienceEventAsync", "'1'"),
            ("GetPartyAsync", "'1'"),
            ("GetUpcomingExperienceEventsAsync", ""),
            ("PromptFeedbackSubmissionAsync", ""),
            ("PromptGameInvite", "player"),
            ("PromptPhoneBook", "player, 'a'"),
            ("PromptRsvpToEventAsync", "'1'"),
        ],
    ),
    (
        "SocialService",
        "client",
        &[("CanSendGameInviteAsync", "player")],
    ),
    (
        "SocialService",
        "server",
        &[
            ("PromptLinkSharing", "player"),
            ("PromptLinkSharingAsync", "player"),
        ],
    ),
    (
        "UserService",
        "server",
        &[("GetUserFromGlobalUserIdAsync", "1")],
    ),
];

const CAPTURES: &Calls = &[(
    "CaptureService",
    "client",
    &[
        ("CaptureScreenshot", "function() print('called') end"),
        (
            "PromptCaptureGalleryPermissionAsync",
            "Enum.CaptureGalleryPermission.ReadAndUpload",
        ),
        (
            "PromptSaveCapturesToGallery",
            "{ 'a' }, function() print('called') end",
        ),
        (
            "PromptShareCapture",
            "Content.fromUri('rbxassetid://1'), '', function() print('called') end, function() print('called') end",
        ),
    ],
)];

fn every_call_fails(calls: &Calls, reason: &str) {
    let mut source = String::from("local player = game:GetService('Players').Alice\n");
    for (class, _, members) in calls {
        for (name, args) in *members {
            let comma = if args.is_empty() { "" } else { ", " };
            source.push_str(&format!(
                "do local s = game:GetService('{class}') print(pcall(s.{name}, s{comma}{args})) end\n"
            ));
        }
    }
    for client in [false, true] {
        let here = if client { "client" } else { "server" };
        let listed = calls.iter().flat_map(|(class, side, members)| {
            members
                .iter()
                .map(move |(name, _)| (*side, format!("false {class}:{name} {reason}")))
        });
        let out = run_as(client, &source);
        assert_eq!(out.len(), listed.clone().count());
        for ((side, expected), line) in listed.zip(out) {
            if side.is_empty() || side == here {
                assert_eq!(line, expected);
            }
        }
    }
}

#[test]
fn platform_calls_say_they_are_offline() {
    every_call_fails(WEB, OFFLINE);
}

#[test]
fn captures_say_rook_has_no_screen_capture() {
    every_call_fails(CAPTURES, NO_CAPTURE);
}

const REFUSALS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "client",
        "ModerationService",
        "BindReviewableContentEventProcessor",
        "1, function() end",
        "false BindReviewableContentEventProcessor() may only be called on the server",
    ),
    (
        "server",
        "SocialService",
        "PromptGameInvite",
        "Instance.new('Folder')",
        "false SocialService:PromptGameInvite First argument should be a Player instance.",
    ),
    ("client", "BadgeService", "AwardBadge", "1, 2", "true false"),
    (
        "client",
        "BadgeService",
        "AwardBadgeAsync",
        "1, 2",
        "true false",
    ),
    (
        "server",
        "AdService",
        "GetAdAvailabilityNowAsync",
        "Enum.AdFormat.RewardedVideo",
        "false Local player is not available",
    ),
    (
        "server",
        "AdService",
        "RegisterDisclosureButton",
        "Instance.new('TextButton'), 'a'",
        "false RegisterDisclosureButton may only be called on the client",
    ),
    (
        "server",
        "AdService",
        "RegisterImpressionSource",
        "Instance.new('Part'), 'a'",
        "false RegisterImpressionSource may only be called on the client",
    ),
    (
        "server",
        "CaptureService",
        "CaptureScreenshot",
        "function() end",
        "false CaptureScreenshot can only be called on the client",
    ),
    ("server", "CaptureService", "StopVideoCapture", "", "true"),
    (
        "server",
        "CaptureService",
        "TakeScreenshotCaptureAsync",
        "function() print('called') end",
        "true",
    ),
    (
        "server",
        "CaptureService",
        "ReadCapturesFromGalleryAsync",
        "",
        "true Enum.ReadCapturesFromGalleryResult.NeedPermission",
    ),
    (
        "server",
        "CaptureService",
        "CheckUploadCaptureStatusAsync",
        "''",
        "false CheckUploadCaptureStatusAsync: Unexpected status code",
    ),
    (
        "server",
        "ExperienceNotificationService",
        "PromptOptIn",
        "",
        "false ExperienceNotificationService:PromptOptIn can only be executed by a local script",
    ),
    (
        "server",
        "GenerationService",
        "LoadGeneratedMeshAsync",
        "'a'",
        "false loadGeneratedMeshAsync can currently only be called from the client",
    ),
    (
        "server",
        "MarketplaceService",
        "GetSubscriptionProductInfoAsync",
        "'EXP-1'",
        "false Can only call GetSubscriptionProductInfoAsync from Script with RunContext = Client",
    ),
    (
        "client",
        "ModerationService",
        "CreateReviewableContentAsync",
        "{}",
        "false CreateReviewableContentAsync() can only be called on the server",
    ),
    (
        "client",
        "OpenCloudService",
        "InvokeAsync",
        "'v2', 'Method', {}",
        "false InvokeAsync should only be called from the server.",
    ),
    (
        "client",
        "PolicyService",
        "CanViewBrandProjectAsync",
        "player, 'a'",
        "false PolicyService:CanViewBrandProjectAsync can only be called on the server",
    ),
    (
        "client",
        "BadgeService",
        "UserHasBadgeAsync",
        "2, 3",
        "false UserHasBadgeAsync: can only query local player",
    ),
    (
        "client",
        "BadgeService",
        "UserHasBadge",
        "1, 3",
        "true false",
    ),
    (
        "server",
        "BadgeService",
        "UserHasBadge",
        "0, 3",
        "false UserHasBadgeAsync: User is invalid or does not exist.",
    ),
    (
        "server",
        "BadgeService",
        "UserHasBadgeAsync",
        "-1, 3",
        "true false",
    ),
    (
        "server",
        "BadgeService",
        "UserHasBadgeAsync",
        "3, 3",
        "false UserHasBadgeAsync: offline badge lookup unavailable for a user outside the session",
    ),
    (
        "server",
        "MarketplaceService",
        "PlayerOwnsAssetAsync",
        "Instance.new('Folder'), 0",
        "false MarketplaceService:PlayerOwnsAsset() second argument is not a valid assetId (supplied assetId was less than 0)",
    ),
    (
        "server",
        "HttpRbxApiService",
        "RequestLimitedAsync",
        "",
        "false Argument 1 missing or nil",
    ),
    (
        "client",
        "RecommendationService",
        "RegisterItemAsync",
        "player, {}",
        "false RegisterItemAsync must run as Server Script.",
    ),
    (
        "client",
        "UserService",
        "GetUserFromGlobalUserIdAsync",
        "1",
        "false UserService: GetUserFromGlobalUserIdAsync can only be called from the server",
    ),
    (
        "server",
        "SocialService",
        "CanSendGameInviteAsync",
        "Instance.new('Folder')",
        "false SocialService:CanSendGameInviteAsync Must be called from a local script.",
    ),
    (
        "client",
        "SocialService",
        "CanSendGameInviteAsync",
        "Instance.new('Folder')",
        "false SocialService:CanSendGameInviteAsync Must prompt the LocalPlayer when called from a local script.",
    ),
    (
        "client",
        "SocialService",
        "CanSendCallInviteAsync",
        "game:GetService('Players').Bob",
        "false SocialService:CanSendCallInviteAsync Must prompt the LocalPlayer when called from a local script.",
    ),
    (
        "client",
        "SocialService",
        "PromptGameInvite",
        "Instance.new('Folder')",
        "false SocialService:PromptGameInvite First argument should be a Player instance.",
    ),
    (
        "client",
        "TeleportService",
        "Teleport",
        "0",
        "false Cannot teleport to invalid place id. Aborting teleport.",
    ),
    (
        "client",
        "TeleportService",
        "TeleportToSpawnByName",
        "0, 'a'",
        "false Cannot teleport to invalid place id. Aborting teleport.",
    ),
    (
        "client",
        "TeleportService",
        "TeleportToPlaceInstance",
        "0, ''",
        "false Cannot teleport to empty instance id. Aborting teleport.",
    ),
    (
        "client",
        "TeleportService",
        "TeleportAsync",
        "0, {}",
        "false TeleportUnknown must be called from a Server",
    ),
    (
        "client",
        "TeleportService",
        "TeleportPartyAsync",
        "0, {}",
        "false TeleportPartyAsync must be called from a Server",
    ),
    (
        "client",
        "TeleportService",
        "TeleportToPrivateServer",
        "0, 'a', {}",
        "false TeleportToPrivateServer can only be called from the server",
    ),
    (
        "client",
        "TeleportService",
        "ReserveServer",
        "0",
        "false TeleportService:ReserveServer can only be called by the server.",
    ),
    (
        "client",
        "TeleportService",
        "ReserveServerAsync",
        "0",
        "false TeleportService:ReserveServer can only be called by the server.",
    ),
    (
        "client",
        "TeleportService",
        "GetPlayerPlaceInstanceAsync",
        "1",
        "false TeleportService::GetPlayerPlaceInstanceAsync can only be called from the server.",
    ),
    ("server", "TeleportService", "Teleport", "0", "true"),
    (
        "server",
        "TeleportService",
        "TeleportToSpawnByName",
        "0, 'a'",
        "true",
    ),
    (
        "server",
        "TeleportService",
        "TeleportAsync",
        "0, {}",
        "false Invalid placeId.",
    ),
    (
        "server",
        "TeleportService",
        "TeleportPartyAsync",
        "0, {}",
        "false Invalid placeId.",
    ),
    (
        "server",
        "TeleportService",
        "TeleportToPrivateServer",
        "0, 'a', {}",
        "false Invalid placeId.",
    ),
    (
        "server",
        "CommerceService",
        "GetCommerceProductInfoAsync",
        "{ 1 }",
        "false Invalid commerceProductId",
    ),
    (
        "server",
        "CommerceService",
        "GetCommerceProductInfoAsync",
        "Instance.new('Part')",
        "false Invalid commerceProductId",
    ),
    (
        "server",
        "CommerceService",
        "UserEligibleForRealWorldCommerceAsync",
        "",
        "false UserEligibleForRealWorldCommerceAsync is not enabled",
    ),
    (
        "server",
        "MLService",
        "CreateSessionAsync",
        "'rbxassetid://1'",
        "false MLService is not enabled",
    ),
    (
        "client",
        "TextService",
        "FilterAndTranslateStringAsync",
        "'a', 1, {}",
        "false Must only be called from server scripts",
    ),
    (
        "client",
        "MarketplaceService",
        "BindReceiptHandler",
        "Enum.ReceiptType.DeveloperProduct, function() end",
        "false BindReceiptHandler can only be called from the server",
    ),
    (
        "client",
        "VoiceChatService",
        "GetChatGroupsAsync",
        "{}",
        "false VoiceChatService:GetChatGroupsAsync is disabled.",
    ),
    (
        "server",
        "VoiceChatService",
        "GetChatGroupsAsync",
        "5",
        "false Unable to cast value to Objects",
    ),
];

#[test]
fn a_platform_call_answers_each_side_as_studio_does() {
    for client in [false, true] {
        let here = if client { "client" } else { "server" };
        let rows = REFUSALS.iter().filter(|row| row.0 == here);
        let mut source = String::from("local player = game:GetService('Players').Alice\n");
        for (_, class, name, args, _) in rows.clone() {
            let comma = if args.is_empty() { "" } else { ", " };
            source.push_str(&format!(
                "do local s = game:GetService('{class}') print(pcall(s.{name}, s{comma}{args})) end\n"
            ));
        }
        let expected: Vec<&str> = rows.map(|row| row.4).collect();
        assert_eq!(run_as(client, &source), expected);
    }
}

#[test]
fn a_server_reserves_no_place_with_a_fresh_code() {
    let out = run_as(
        false,
        r#"
        local code, id = game:GetService("TeleportService"):ReserveServer(0)
        print(#code, id == "")
        "#,
    );
    assert_eq!(out, ["36 true"]);
}

#[test]
fn a_web_stream_to_a_closed_port_fails_then_closes() {
    expect(
        r#"
        local http = game:GetService("HttpService")
        local c = http:CreateWebStreamClient(Enum.WebStreamClientType.WebSocket, { Url = "ws://127.0.0.1:9" })
        local events = {}
        c.Error:Connect(function(code) table.insert(events, "Error:" .. code) end)
        c.Closed:Connect(function() table.insert(events, "Closed") end)
        print(typeof(c), c.ClassName, c:IsA("Object"), c.ConnectionState)
        print(pcall(function() return c.Name end))
        print(pcall(c.Send, c))
        print(pcall(c.Send, c, {}))
        print(pcall(c.Send, workspace, "a"))
        task.wait()
        print(table.concat(events, " "), c.ConnectionState)
        print(pcall(c.Send, c, "a"))
        print(pcall(c.Close, c))
        print(pcall(c.Close, c))
        "#,
        2,
        &[
            "Object WebStreamClient true Enum.WebStreamClientState.Connecting",
            "false Name is not a valid member of WebStreamClient",
            "false Argument 1 missing or nil",
            "true",
            "false Expected ':' not '.' calling member function Send",
            "Error:400 Closed Enum.WebStreamClientState.Closed",
            "true",
            "true",
            "true",
        ],
    );
}

#[test]
fn platform_calls_check_their_arguments_first() {
    let out = run_as(
        false,
        r#"
        local market, groups = game:GetService("MarketplaceService"), game:GetService("GroupService")
        local analytics = game:GetService("AnalyticsService")
        local player = game:GetService("Players").Alice
        print(pcall(function() market:PromptPurchase() end))
        print(pcall(function() market:PromptProductPurchase(player) end))
        print(pcall(function() market:GetProductInfoAsync(1, "Nothing") end))
        print(pcall(function() groups:GetGroupInfoAsync("x") end))
        print(pcall(function() analytics:LogCustomEvent(player) end))
        print(pcall(function() analytics:LogEconomyEvent(player, "Up", "Coins", 1, 1, "Shop") end))
        "#,
    );
    assert_eq!(
        out,
        [
            "false Argument 1 missing or nil",
            "false Argument 2 missing or nil",
            "false Unable to cast string to InfoType",
            "false Unable to cast string to int64",
            "false Argument 2 missing or nil",
            "false Unable to cast string to AnalyticsEconomyFlowType",
        ]
    );
}

const ANALYTICS: &str = r#"
    local service = game:GetService("AnalyticsService")
    local player = game:GetService("Players").Alice
    local fields = { [Enum.AnalyticsCustomFieldKeys.CustomField01.Name] = "a" }
    local function show(name, ...) print(name, pcall(service[name], service, ...)) end
    show("LogCustomEvent", player, "a", 1, fields)
    show("LogEconomyEvent", player, Enum.AnalyticsEconomyFlowType.Source, "Coins", 1, 1, "Shop")
    show("LogFunnelStepEvent", player, "a")
    show("LogJourneyEvent", player, "a", "b")
    show("LogOnboardingFunnelStepEvent", player, 1)
    show("LogProgressionCompleteEvent", player, "a", 1)
    show("LogProgressionEvent", player, "a", Enum.AnalyticsProgressionType.Start, 1)
    show("LogProgressionFailEvent", player, "a", 1)
    show("LogProgressionStartEvent", player, "a", 1)
"#;

const LOGS: [&str; 9] = [
    "LogCustomEvent",
    "LogEconomyEvent",
    "LogFunnelStepEvent",
    "LogJourneyEvent",
    "LogOnboardingFunnelStepEvent",
    "LogProgressionCompleteEvent",
    "LogProgressionEvent",
    "LogProgressionFailEvent",
    "LogProgressionStartEvent",
];

#[test]
fn analytics_events_go_nowhere_on_both_sides() {
    for client in [false, true] {
        assert_eq!(
            run_as(client, ANALYTICS),
            LOGS.map(|name| format!("{name} true"))
        );
    }
}

#[test]
fn older_analytics_events_go_nowhere() {
    let out = run_as(
        false,
        r#"
        local service = game:GetService("AnalyticsService")
        local player = game:GetService("Players").Alice
        print(pcall(service.FireCustomEvent, service, player, "a", {}))
        print(pcall(service.FireEvent, service, "a", 1))
        print(pcall(service.FireInGameEconomyEvent, service, player, "a", Enum.AnalyticsEconomyAction.Spend, "b", 1, "c", {}, {}))
        print(pcall(service.FireLogEvent, service, player, Enum.AnalyticsLogLevel.Error, "a", {}, {}))
        print(pcall(service.FirePlayerProgressionEvent, service, player, "a", Enum.AnalyticsProgressionStatus.Begin, {}, {}, {}))
        "#,
    );
    assert_eq!(out, ["true"; 5]);
}

const SEGMENTS: &str = r#"
    local service = game:GetService("AnalyticsService")
    local ok, segments = pcall(service.GetPlayerSegmentsAsync, service, game:GetService("Players").Alice)
    if not ok then print(segments) return end
    print(segments.HasData, segments.ActivePayerStatus, segments.WhenUserFirstPlayed)
    print(segments.PlatformSpenderStatus, segments.ExperienceActivationStatus)
    print(segments.EngagementLevel, segments.PlatformActivationStatus)
    print(segments.UserNewReturningStatus, segments.UserAcquisitionSource)
"#;

#[test]
fn a_player_without_segment_data_is_unknown() {
    assert_eq!(
        run_as(false, SEGMENTS),
        [
            "false Enum.ActivePayerStatus.Unknown Enum.WhenUserFirstPlayed.Unknown",
            "Enum.PlayerPlatformSpenderStatus.Unknown Enum.ExperienceActivationStatus.Unknown",
            "Enum.EngagementLevel.Unknown Enum.PlayerPlatformActivationStatus.Unknown",
            "Enum.UserNewReturningStatus.Unknown Enum.UserAcquisitionSource.Unknown",
        ]
    );
    assert_eq!(
        run_as(true, SEGMENTS),
        ["AnalyticsService:GetPlayerSegmentsAsync can only be called on the server"]
    );
}

const ADS: &str = r#"
    local service = game:GetService("AdService")
    local player = game:GetService("Players").Alice
    local reward = service:CreateAdRewardFromDevProductId(5)
    print(typeof(reward))
    local ok, result = pcall(service.GetAdAvailabilityNowAsync, service, Enum.AdFormat.RewardedVideo)
    print(ok, if ok then result.AdAvailabilityResult else result)
    print(pcall(service.ShowRewardedVideoAdAsync, service, player, reward))
    print(pcall(service.RegisterAdOpportunityAsync, service, Instance.new("TextButton")))
    print(pcall(service.UnregisterAdOpportunity, service, Instance.new("TextButton")))
    print(pcall(service.ShowVideoAd, service))
"#;

#[test]
fn no_ad_is_ever_available_or_shown() {
    assert_eq!(
        run_as(false, ADS),
        [
            "AdReward".to_owned(),
            "false Local player is not available".into(),
            "true Enum.ShowAdResult.AdNotReady".into(),
            "false RegisterAdOpportunityAsync can only be called from the client.".into(),
            "true".into(),
            "true".into(),
        ]
    );
    assert_eq!(
        run_as(true, ADS),
        [
            "AdReward",
            "true Enum.AdAvailabilityResult.NoFill",
            "false AdService:ShowRewardedVideoAdAsync can only be called on the server",
            "true",
            "true",
            "true",
        ]
    );
}

#[test]
fn a_rewarded_ad_needs_an_ad_reward() {
    let out = run_as(
        false,
        r#"
        local service = game:GetService("AdService")
        local player = game:GetService("Players").Alice
        print(pcall(function() service:CreateAdRewardFromDevProductId("x") end))
        print(pcall(function() service:ShowRewardedVideoAdAsync(player) end))
        print(pcall(function() service:ShowRewardedVideoAdAsync(player, 5) end))
        print(pcall(function() return service:CreateAdRewardFromDevProductId(5).Price end))
        "#,
    );
    assert_eq!(
        out,
        [
            "false Unable to cast string to int64",
            "false Argument 2 missing or nil",
            "false Unable to cast double to AdReward",
            "false 'Price' is not a valid member of AdReward",
        ]
    );
}

#[test]
fn capturing_reports_an_unsupported_device() {
    let rt = client_runtime();
    rt.run_source(
        "Workspace.Script",
        r#"
        local service = game:GetService("CaptureService")
        service:TakeScreenshotCaptureAsync(function(result, capture) print("callback", result, capture) end)
        print("after")
        print(service:StartVideoCaptureAsync(function() print("called") end))
        print(service:StopVideoCapture())
        print(service:ReadCapturesFromGalleryAsync())
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 1),
        [
            "after",
            "Enum.VideoCaptureStartedResult.NoDeviceSupport",
            "",
            "Enum.ReadCapturesFromGalleryResult.NeedPermission nil",
            "callback Enum.ScreenshotCaptureResult.NoDeviceSupport nil",
        ]
    );
}

#[test]
fn a_badge_endpoint_is_asked_about_a_user_outside_the_session() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.set_endpoints(std::sync::Arc::new(
        rook_platform::endpoints::Endpoints::new(Some("http://127.0.0.1:9"), []),
    ));
    rt.run_source(
        "Workspace.Script",
        "game:GetService('BadgeService'):UserHasBadgeAsync(3, 3)",
        None,
    )
    .unwrap();
    assert_eq!(rt.take_web_requests().len(), 1);
}

#[test]
fn old_spellings_answer_as_their_replacements_do() {
    let out = run_as(
        false,
        r#"
        local badges, market = game:GetService("BadgeService"), game:GetService("MarketplaceService")
        local player = game:GetService("Players").Alice
        print(badges:UserHasBadge(1, 2), badges:UserHasBadgeAsync(1, 2))
        print(market:PlayerOwnsAsset(player, 2), market:PlayerOwnsAssetAsync(player, 2))
        print(badges:IsLegal(2))
        "#,
    );
    assert_eq!(out, ["false false", "false false", "true"]);
}

#[test]
fn receipt_handlers_bind_once_for_each_product() {
    let out = run_as(
        false,
        r#"
        local market = game:GetService("MarketplaceService")
        local kinds = Enum.ReceiptType
        local function handler() print("called") return Enum.ReceiptDecision.Processed end
        local function bind(...)
            local ok, result = pcall(market.BindReceiptHandler, market, ...)
            print(ok, if ok then typeof(result) else result)
            return result
        end
        local all = bind(kinds.DeveloperProduct, handler)
        bind(kinds.DeveloperProduct, handler)
        bind(kinds.RobuxTransferSender, handler)
        local some = bind(kinds.DeveloperProduct, handler, { 1, 2 })
        bind(kinds.DeveloperProduct, handler, { 3, 2 })
        bind(kinds.DeveloperProduct, handler, { 3 })
        bind(kinds.RobuxTransferReceiver, handler, { 1 })
        all:Disconnect()
        some:Disconnect()
        print(all.Connected, some.Connected)
        bind(kinds.DeveloperProduct, handler)
        bind(kinds.DeveloperProduct, handler, { 2 })
        bind(kinds.DeveloperProduct)
        bind("Gift", handler)
        bind(kinds.DeveloperProduct, handler, { "x" })
        "#,
    );
    let bound = "true RBXScriptConnection";
    let refused = "false BindReceiptHandler:";
    let taken =
        format!("{refused} a handler is already registered for this ReceiptType and ProductId");
    assert_eq!(
        out,
        [
            bound.to_owned(),
            format!("{refused} a catch-all handler is already registered for this ReceiptType"),
            bound.into(),
            bound.into(),
            taken,
            bound.into(),
            format!("{refused} filters are not supported for RobuxTransfer receipt types"),
            "false false".into(),
            bound.into(),
            bound.into(),
            "false Argument 2 missing or nil".into(),
            "false Unable to cast string to ReceiptType".into(),
            "false Unable to cast string to int64".into(),
        ]
    );
}

const MODERATION: &str = r#"
    local service = game:GetService("ModerationService")
    local ok, connection = pcall(function()
        return service:BindReviewableContentEventProcessor(1, function() print("called") return true end)
    end)
    if not ok then print(connection) return end
    print(typeof(connection), connection.Connected)
    connection:Disconnect()
    print(connection.Connected)
    print(pcall(service.BindReviewableContentEventProcessor, service, 1))
    print(pcall(service.CreateReviewableContentKey, service, Content.fromUri("rbxassetid://1")))
"#;

#[test]
fn review_processors_bind_on_the_server_and_other_content_has_no_key() {
    assert_eq!(
        run_as(false, MODERATION),
        [
            "RBXScriptConnection true",
            "false",
            "false Argument 2 missing or nil",
            "false Unsupported content format",
        ]
    );
    assert_eq!(
        run_as(true, MODERATION),
        ["BindReviewableContentEventProcessor() may only be called on the server"]
    );
}

#[test]
fn the_retired_open_cloud_api_is_not_enabled() {
    let out = run_as(
        false,
        "print(pcall(function() return game:GetService('OpenCloudService'):GetApiV1() end))",
    );
    assert_eq!(out, ["false API is not enabled"]);
}

const RECOMMENDATIONS: &str = r#"
    local service = game:GetService("RecommendationService")
    print(pcall(service.LogActionEvent, service, Enum.RecommendationActionType.Play, "00000000-0000-4000-8000-000000000000", "b"))
    print(pcall(service.LogImpressionEvent, service, Enum.RecommendationImpressionType.View, "00000000-0000-4000-8000-000000000000", "b", { Duration = 1 }))
    print(pcall(service.LogPreferenceEvent, service, Enum.RecommendationPreferenceType:GetEnumItems()[1],
        Enum.RecommendationPreferenceTargetType:GetEnumItems()[1], "a"))
"#;

#[test]
fn recommendation_events_go_nowhere_and_only_from_a_client() {
    assert_eq!(run_as(true, RECOMMENDATIONS), ["true"; 3]);
    assert_eq!(
        run_as(false, RECOMMENDATIONS),
        [
            "LogImpressionEvent",
            "LogImpressionEvent",
            "LogPreferenceEvent"
        ]
        .map(|name| format!("false {name} should only be called with Client Run Context"))
    );
    let not_a_uuid = "false itemId is not a UUID, please provide the itemId returned from \
                      RegisterItemAsync or GenerateItemListAsync";
    assert_eq!(
        run_as(
            true,
            "print(pcall(function() game:GetService('RecommendationService'):LogActionEvent(Enum.RecommendationActionType.Play, 'a', 'b') end))"
        ),
        [not_a_uuid]
    );
}

#[test]
fn party_members_are_the_players_with_that_party_id() {
    let mut dom = Dom::new();
    let players = dom.get_service("Players").unwrap();
    for (name, party) in [("Alice", "red"), ("Bob", "blue"), ("Cleo", "red")] {
        let id = dom.create_by_name("Player").unwrap();
        dom.set_name(id, name.to_owned()).unwrap();
        dom.set_property_by_name(id, "PartyId", Value::String(party.into()))
            .unwrap();
        dom.set_parent(id, Some(players)).unwrap();
    }
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local service = game:GetService("SocialService")
        print(#service:GetPlayersByPartyId(""))
        for _, party in { "red", "green" } do
            local names = {}
            for _, player in service:GetPlayersByPartyId(party) do table.insert(names, player.Name) end
            print(party, #names, table.concat(names, " "))
        end
        service:HideSelfView()
        service:ShowSelfView()
        service:ShowSelfView(Enum.SelfViewPosition.TopLeft)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["0", "red 2 Alice Cleo", "green 0 "]);
}

#[test]
fn assistant_generation_members_are_refused_by_capability() {
    let names = [
        "GetGenerationBalanceAsync",
        "GetGenerationDetailsAsync",
        "GetGenerationModelSchemaAsync",
        "GetModelGenerationStatus",
        "ListGenerationModelsAsync",
        "LoadModelGenerationResultAsync",
        "StartModelGenerationAsync",
    ];
    let calls: String = names
        .iter()
        .map(|name| format!("print(pcall(function() service:{name}() end))\n"))
        .collect();
    let out = run_as(
        false,
        &format!("local service = game:GetService('GenerationService')\n{calls}"),
    );
    assert_eq!(
        out,
        names.map(|name| format!(
            "false The current thread cannot call '{name}' (lacking capability Assistant)"
        ))
    );
}

#[test]
fn a_member_behind_a_capability_says_so_before_it_looks_at_its_receiver() {
    let out = run_as(
        false,
        "print(pcall(function() return game:GetService('GenerationService').GetGenerationBalanceAsync(workspace) end))",
    );
    assert_eq!(
        out,
        [
            "false The current thread cannot call 'GetGenerationBalanceAsync' (lacking capability Assistant)"
        ]
    );
}

#[test]
fn an_ad_portal_hides_its_invalid_reason() {
    expect(
        r#"
        local portal = Instance.new("AdPortal")
        print(pcall(function() return portal.PortalInvalidReason end))
        print(pcall(function() portal.PortalInvalidReason = "x" end))
        "#,
        0,
        &[
            "false PortalInvalidReason is not a valid member of AdPortal \"AdPortal\"",
            "false PortalInvalidReason is not a valid member of AdPortal \"AdPortal\"",
        ],
    );
}

#[test]
fn an_ad_portal_takes_only_a_part_and_names_what_scripts_cannot_reach() {
    expect(
        r#"
        local portal = Instance.new("AdPortal")
        print(pcall(function() return portal:GetPropertyChangedSignal("PortalInvalidReason") end))
        print(pcall(function() return portal:GetPropertyChangedSignal("PortalVersion") end))
        print(pcall(function() portal.Parent = Instance.new("Folder") end))
        portal.Parent = Instance.new("Part")
        print(portal.Parent.ClassName)
        "#,
        0,
        &[
            "false PortalInvalidReason is not a scriptable property.",
            "false The current thread cannot read 'PortalVersion' (lacking capability RobloxScript)",
            "false AdPortal must be parented to a Part.",
            "Part",
        ],
    );
}

#[test]
fn ad_rewards_compare_by_product_and_hold_no_member() {
    expect(
        r#"
        local service = game:GetService("AdService")
        local reward = service:CreateAdRewardFromDevProductId(1)
        print(reward == service:CreateAdRewardFromDevProductId(1), reward == service:CreateAdRewardFromDevProductId(2))
        print(reward)
        print(pcall(function() return reward.Name end))
        print(pcall(function() reward.ProductId = 2 end))
        local integrity = game:GetService("IntegrityService")
        print(integrity.ClassName, integrity.Name)
        "#,
        0,
        &[
            "true false",
            "AdReward { type = DevProduct, productId = 1 }",
            "false 'Name' is not a valid member of AdReward",
            "false ProductId is not a valid member of AdReward",
            "IntegrityService Instance",
        ],
    );
}

#[test]
fn a_client_is_told_no_party_members() {
    let out = run_as(
        true,
        r#"
        local service = game:GetService("SocialService")
        print(pcall(service.GetPlayersByPartyId, service, ""))
        "#,
    );
    assert_eq!(
        out,
        ["false SocialService:GetPlayersByPartyId Must be called from a server script."]
    );
}

#[test]
fn objects_only_roblox_hands_out_cannot_be_made() {
    let classes = [
        "Capture",
        "MLSession",
        "OpenCloudApiV1",
        "TextFilterTranslatedResult",
        "WebStreamClient",
    ];
    let source: String = classes
        .iter()
        .map(|class| format!("print(pcall(Instance.new, '{class}'))\n"))
        .collect();
    let expected =
        classes.map(|class| format!("false Unable to create an Instance of type \"{class}\""));
    assert_eq!(run_as(false, &source), expected);
}

const GALLERY_CALLS: &str = r#"
    local service = game:GetService("CaptureService")
    local capture = workspace:FindFirstChildOfClass("Capture")
    local function show(name, ...) print(name, pcall(service[name], service, ...)) end
    show("StartUploadCaptureAsync", capture)
    show("UploadCaptureAsync", capture)
"#;

fn run_with_a_capture(client: bool, source: &str) -> Vec<String> {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let capture = dom.create_by_name("Capture").unwrap();
    dom.set_parent(capture, Some(workspace)).unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = client;
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, 0)
}

#[test]
fn uploading_a_capture_needs_permission_and_only_on_a_client() {
    let names = ["StartUploadCaptureAsync", "UploadCaptureAsync"];
    assert_eq!(
        run_with_a_capture(true, GALLERY_CALLS),
        names.map(|name| format!("{name} true Enum.UploadCaptureResult.NeedPermission nil"))
    );
    assert_eq!(
        run_with_a_capture(false, GALLERY_CALLS),
        names.map(|name| format!(
            "{name} false CaptureService:{name} can only be called on the client"
        ))
    );
}

#[test]
fn uploading_a_capture_checks_its_argument() {
    let out = run_as(
        true,
        r#"
        local service = game:GetService("CaptureService")
        for _, name in { "StartUploadCaptureAsync", "UploadCaptureAsync" } do
            print(pcall(service[name], service))
            print(pcall(service[name], service, 5))
        end
        "#,
    );
    assert_eq!(
        out,
        [
            "false Argument 1 missing or nil",
            "false Unable to cast value to Object",
        ]
        .repeat(2)
    );
}

const SECRETS: &str = r#"
    local http = game:GetService("HttpService")
    for _, key in { "missing", "", {}, 5, true, workspace } do
        print(pcall(http.GetSecret, http, key))
    end
    print(pcall(http.GetSecret, http))
    print(pcall(http.GetSecret, http, nil))
"#;

#[test]
fn http_has_no_secrets() {
    let mut expected = vec!["false Can't find secret with given key"; 6];
    expected.extend(["false Argument 1 missing or nil"; 2]);
    for client in [false, true] {
        assert_eq!(run_as(client, SECRETS), expected);
    }
}

const STREAMS: &str = r#"
    local http = game:GetService("HttpService")
    local T = Enum.WebStreamClientType
    local function show(kind, options)
        print(select(2, pcall(http.CreateWebStreamClient, http, kind, options)))
    end
    for _, kind in { T.SSE, T.RawStream } do
        show(kind, { Url = "" })
        for _, url in { "ws://example.com", "wss://example.com", "ftp://example.com", "example.com", "ws://127.0.0.1:9" } do
            show(kind, { Url = url })
        end
        show(kind, { Url = "http://127.0.0.1:9" })
        for _, url in { "http://example.com", "https://example.com", "http://localhost:9" } do
            show(kind, { Url = url })
        end
    end
    for _, url in { "http://example.com", "https://example.com", "ftp://example.com", "example.com", "", "http://127.0.0.1:9" } do
        show(T.WebSocket, { Url = url })
    end
    for _, url in { "ws://example.com", "wss://example.com", "ws://127.0.0.1:9" } do
        show(T.WebSocket, { Url = url })
    end
    local url = "https://example.com"
    show(T.SSE, {})
    show(T.SSE, { Url = 5 })
    show(T.SSE, { url = url })
    show(T.SSE, { Url = url, Nope = 1 })
    show(T.SSE, { Url = url, Method = "POST", Body = "x" })
    show(T.SSE, { Url = url, Method = "NOPE" })
    show(T.SSE, { Url = url, Method = 5 })
    show(T.SSE, { Url = url, Headers = 5 })
    show(T.SSE, { Url = url, Headers = { A = {} } })
    show(T.SSE, { Url = url, Method = "GET", Body = "x" })
    show(0, { Url = url })
    show("SSE", { Url = url })
    show(T.SSE, { url })
    show("Nothing", {})
    show(T.SSE)
    show(T.SSE, 5)
    print(select(2, pcall(http.CreateWebStreamClient, http)))
"#;

#[test]
fn a_web_stream_checks_options_then_url_then_permission() {
    for client in [false, true] {
        let permission = if client {
            "Http requests can only be executed by game server"
        } else {
            "HTTP requests are not enabled. Enable via Experience Settings"
        };
        let private = "Request to private/reserved IP addresses is not allowed";
        let mut expected = Vec::new();
        for _ in 0..2 {
            expected.push("Empty URL");
            expected.extend(["URL must be http"; 5]);
            expected.push(private);
            expected.extend([permission; 3]);
        }
        expected.extend(["URL must be ws"; 6]);
        expected.extend(["WebStreamClient"; 3]);
        expected.extend([
            "Invalid request options",
            "Variant cast failed",
            "Unrecognized request option url",
            "Unrecognized request option Nope",
            permission,
            permission,
            "Invalid request options, Method should be a string",
            "Invalid request options, Headers should be a table",
            "Header A must have its value be a string or secret!",
            "Invalid request options, Body should be empty for 'GET' or 'HEAD' method",
            permission,
            permission,
            "Unable to cast Array to Dictionary",
            "Unable to cast string to WebStreamClientType",
            "Argument 2 missing or nil",
            "Unable to cast double to Dictionary",
            "Argument 1 missing or nil",
        ]);
        assert_eq!(run_as(client, STREAMS), expected);
    }
}

#[test]
fn a_request_checks_its_options_and_address() {
    let source = r#"
        local http = game:GetService("HttpService")
        for _, options in { { Url = "http://127.0.0.1:9" }, {}, { Url = "http://localhost:9" } } do
            print(select(2, pcall(http.RequestAsync, http, options)))
        end
    "#;
    for client in [false, true] {
        assert_eq!(
            run_as(client, source),
            [
                "Request to private/reserved IP addresses is not allowed",
                "Invalid request options",
                if client {
                    "Http requests can only be executed by game server"
                } else {
                    "HTTP requests are not enabled. Enable via Experience Settings"
                },
            ]
        );
    }
}

#[test]
fn only_a_server_assigns_the_device_trust_callback() {
    let source = r#"
        local service = game:GetService("IntegrityService")
        local function try(value)
            print(pcall(function() service.EvaluatePlayerDeviceTrust = value end))
        end
        try(function() end)
        try(nil)
        try("text")
        print(pcall(function() return service.EvaluatePlayerDeviceTrust end))
        "#;
    let refused_read = "false EvaluatePlayerDeviceTrust is a callback member of IntegrityService; you can only set the callback value, get is not available";
    for (client, assigned) in [
        (false, "true"),
        (
            true,
            "false EvaluatePlayerDeviceTrust can only be assigned on the server",
        ),
    ] {
        assert_eq!(
            run_as(client, source),
            [assigned, assigned, assigned, refused_read],
            "client {client}"
        );
    }
}

#[test]
fn a_screenshot_succeeds_only_with_a_frame_from_the_host() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.set_screen_capture(true);
    rt.run_source(
        "Workspace.Script",
        r#"
        local service = game:GetService("CaptureService")
        for _, name in { "taken", "short", "failed" } do
            service:TakeScreenshotCaptureAsync(function(result, capture)
                print(name, result, typeof(capture))
                if capture then
                    print(capture.ClassName, capture:IsA("Capture"), typeof(capture.CaptureTime))
                    print(pcall(function() capture.CaptureTime = DateTime.fromUnixTimestamp(0) end))
                    print(pcall(function() return capture.FilePathString end))
                end
            end)
        end
        "#,
        None,
    )
    .unwrap();
    let requests = rt.take_capture_requests();
    let frame = |bytes| CaptureFrame {
        width: 2,
        height: 1,
        pixels: vec![255; bytes],
    };
    assert_eq!(requests.len(), 3);
    assert!(requests.iter().all(|r| !r.screen_gui));
    rt.deliver_capture(requests[0].id, Some(&frame(8)));
    rt.deliver_capture(requests[1].id, Some(&frame(7)));
    rt.deliver_capture(requests[2].id, None);
    assert_eq!(
        finish(&rt, 0),
        [
            "taken Enum.ScreenshotCaptureResult.Success Object",
            "ScreenshotCapture true DateTime",
            "false Unable to assign property CaptureTime. Property is read only",
            "false The current thread cannot read 'FilePathString' (lacking capability RobloxScript)",
            "short Enum.ScreenshotCaptureResult.NoDeviceSupport nil",
            "failed Enum.ScreenshotCaptureResult.NoDeviceSupport nil",
        ]
    );
    rt.lua().gc_collect().unwrap();
    rt.lua().gc_collect().unwrap();
    let end = rt.world().dom.journal().end();
    rt.trim_journal(end);
    assert!(rt.world().captures.made.is_empty());
}

fn client_runtime() -> Runtime {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt
}

#[test]
fn a_screenshot_takes_screen_gui_only_for_the_all_capture_mode() {
    let rt = client_runtime();
    rt.set_screen_capture(true);
    rt.run_source(
        "Workspace.Script",
        r#"
        local service = game:GetService("CaptureService")
        for _, params in {
            {},
            { UnusedField = true },
            { UICaptureMode = "All" },
            { UICaptureMode = Enum.Material.Grass },
            { UICaptureMode = Enum.UICaptureMode.None },
            { UICaptureMode = Enum.UICaptureMode.All },
        } do
            service:TakeScreenshotCaptureAsync(print, params)
        end
        service:TakeScreenshotCaptureAsync(print)
        "#,
        None,
    )
    .unwrap();
    let screen_gui: Vec<_> = rt
        .take_capture_requests()
        .iter()
        .map(|r| r.screen_gui)
        .collect();
    assert_eq!(screen_gui, [false, false, false, false, false, true, false]);
}

#[test]
fn a_screenshot_asked_before_the_first_frame_waits_for_a_host() {
    let asked = |hosted| {
        let rt = client_runtime();
        rt.run_source(
            "Workspace.Script",
            "game:GetService('CaptureService'):TakeScreenshotCaptureAsync(print)",
            None,
        )
        .unwrap();
        if hosted {
            rt.set_screen_capture(true);
        }
        let log = finish(&rt, 1);
        (rt.take_capture_requests().len(), log)
    };
    assert_eq!(asked(true), (1, Vec::new()));
    let refused = "Enum.ScreenshotCaptureResult.NoDeviceSupport nil".to_owned();
    assert_eq!(asked(false), (0, vec![refused]));
}

fn server_with_two_players() -> Runtime {
    let mut dom = Dom::new();
    let players = dom.get_service("Players").unwrap();
    for (name, id) in [("Here", 42), ("There", 43)] {
        let player = dom.create_by_name("Player").unwrap();
        dom.set_name(player, name.to_owned()).unwrap();
        dom.set_property_by_name(player, "UserId", Value::Int64(id))
            .unwrap();
        dom.set_parent(player, Some(players)).unwrap();
    }
    Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

const ASK: &str = r#"
    local function ask(label, service, name, ...)
        local target = game:GetService(service)
        local ok, problem = pcall(target[name], target, ...)
        print(label, if ok then "answered" elseif string.find(problem, "lookup unavailable") then "unavailable" else "refused")
    end
"#;

#[test]
fn chat_permission_is_unavailable_only_where_it_may_be_asked() {
    let rt = server_with_two_players();
    rt.run_source(
        "Script",
        &format!(
            r#"{ASK}
        local players = game:GetService("Players")
        local here, there, gone = players.Here.User, players.There.User, User.fromId(999)
        ask("one present", "TextChatService", "CanUserChatAsync", here)
        ask("one absent", "TextChatService", "CanUserChatAsync", gone)
        ask("one missing", "TextChatService", "CanUserChatAsync")
        ask("one invalid", "TextChatService", "CanUserChatAsync", "x")
        ask("both present", "TextChatService", "CanUsersChatAsync", here, there)
        ask("sender absent", "TextChatService", "CanUsersChatAsync", gone, there)
        ask("receiver absent", "TextChatService", "CanUsersChatAsync", here, gone)
        ask("receiver missing", "TextChatService", "CanUsersChatAsync", here)
        ask("legacy one present", "Chat", "CanUserChatAsync", 42)
        ask("legacy one absent", "Chat", "CanUserChatAsync", 999)
        ask("legacy both present", "Chat", "CanUsersChatAsync", 42, 43)
        ask("legacy receiver absent", "Chat", "CanUsersChatAsync", 42, 999)
        "#
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 1),
        [
            "one present unavailable",
            "one absent refused",
            "one missing refused",
            "one invalid refused",
            "both present unavailable",
            "sender absent refused",
            "receiver absent refused",
            "receiver missing refused",
            "legacy one present unavailable",
            "legacy one absent refused",
            "legacy both present unavailable",
            "legacy receiver absent refused",
        ]
    );
}

#[test]
fn policy_info_is_unavailable_only_for_a_player() {
    let rt = server_with_two_players();
    rt.run_source(
        "Script",
        &format!(
            r#"{ASK}
        for _, row in {{
            {{ "player", game.Players.Here }},
            {{ "part", Instance.new("Part") }},
            {{ "folder", Instance.new("Folder") }},
            {{ "players", game.Players }},
            {{ "workspace", workspace }},
            {{ "number", 42 }},
        }} do
            ask(row[1], "PolicyService", "GetPolicyInfoForPlayerAsync", row[2])
        end
        ask("missing", "PolicyService", "GetPolicyInfoForPlayerAsync")
        "#
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 1),
        [
            "player unavailable",
            "part refused",
            "folder refused",
            "players refused",
            "workspace refused",
            "number refused",
            "missing refused",
        ]
    );
}

#[test]
fn a_client_is_refused_permission_questions_about_other_players() {
    let rt = server_with_two_players();
    {
        let mut world = rt.world_mut();
        let players = world.dom.find_service("Players").unwrap();
        let here = world.dom.children(players)[0];
        world
            .dom
            .set_property_by_name(players, "LocalPlayer", Value::Ref(Some(here.to_ref())))
            .unwrap();
        world.is_client = true;
    }
    rt.run_source(
        "Script",
        &format!(
            r#"{ASK}
        local players = game:GetService("Players")
        local here, there = players.Here, players.There
        ask("own", "TextChatService", "CanUserChatAsync", here.User)
        ask("other", "TextChatService", "CanUserChatAsync", there.User)
        ask("pair", "TextChatService", "CanUsersChatAsync", here.User, there.User)
        ask("legacy own", "Chat", "CanUserChatAsync", 42)
        ask("legacy other", "Chat", "CanUserChatAsync", 43)
        ask("legacy pair", "Chat", "CanUsersChatAsync", 42, 43)
        ask("own policy", "PolicyService", "GetPolicyInfoForPlayerAsync", here)
        ask("other policy", "PolicyService", "GetPolicyInfoForPlayerAsync", there)
        "#
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 1),
        [
            "own unavailable",
            "other refused",
            "pair refused",
            "legacy own unavailable",
            "legacy other refused",
            "legacy pair refused",
            "own policy unavailable",
            "other policy refused",
        ]
    );
}
