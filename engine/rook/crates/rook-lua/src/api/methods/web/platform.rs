use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mlua::{
    AnyUserData, Lua, MetaMethod, UserData, UserDataFields, UserDataMethods, Value as LuaValue,
};
use rook_dom::InstanceId;

use super::storage_connection::SignalConnection;
use crate::api::methods::characters::players_of;
use crate::api::methods::offline::{Side, require_side, unavailable};
use crate::api::methods::{RawMethod, ret_instances};
use crate::api::scripts::caller_is_core;
use crate::runtime::ctx::args::{Args, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::Job;
use crate::types::enums::{enum_item, item_name};
use crate::types::members::{Wording, add_unknown, not_a_member};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Unavailable,
    NoCapture,
    Dropped,
}

use Answer::{Dropped, NoCapture, Unavailable};
use Side::{Client, Either, Server};

type Group = (&'static str, Side, Answer, &'static [&'static str]);

const METHODS: &[Group] = &[
    (
        "AdService",
        Either,
        Unavailable,
        &["GetCampaignEligibilityAsync"],
    ),
    (
        "AdService",
        Client,
        Unavailable,
        &["RegisterDisclosureButton", "RegisterImpressionSource"],
    ),
    (
        "AdService",
        Client,
        Dropped,
        &["RegisterAdOpportunityAsync"],
    ),
    (
        "AdService",
        Either,
        Dropped,
        &["ShowVideoAd", "UnregisterAdOpportunity"],
    ),
    (
        "AnalyticsService",
        Server,
        Dropped,
        &[
            "LogCustomEvent",
            "LogEconomyEvent",
            "LogFunnelStepEvent",
            "LogJourneyEvent",
            "LogOnboardingFunnelStepEvent",
            "LogProgressionCompleteEvent",
            "LogProgressionEvent",
            "LogProgressionFailEvent",
            "LogProgressionStartEvent",
        ],
    ),
    (
        "AnalyticsService",
        Either,
        Dropped,
        &[
            "FireCustomEvent",
            "FireEvent",
            "FireInGameEconomyEvent",
            "FireLogEvent",
            "FirePlayerProgressionEvent",
        ],
    ),
    (
        "BadgeService",
        Server,
        Unavailable,
        &["AwardBadge", "AwardBadgeAsync"],
    ),
    (
        "BadgeService",
        Either,
        Unavailable,
        &[
            "CheckUserBadgesAsync",
            "GetBadgeInfoAsync",
            "GetUserBadgesAsync",
            "IsDisabled",
        ],
    ),
    (
        "CaptureService",
        Client,
        NoCapture,
        &[
            "CaptureScreenshot",
            "PromptCaptureGalleryPermissionAsync",
            "PromptSaveCapturesToGallery",
            "PromptShareCapture",
        ],
    ),
    (
        "CaptureService",
        Client,
        Unavailable,
        &["CheckUploadCaptureStatusAsync"],
    ),
    ("CaptureService", Client, Dropped, &["StopVideoCapture"]),
    (
        "CommerceService",
        Either,
        Unavailable,
        &[
            "GetCommerceProductInfoAsync",
            "PromptCommerceProductPurchase",
            "PromptRealWorldCommerceBrowser",
            "UserEligibleForRealWorldCommerceAsync",
        ],
    ),
    (
        "ExperienceNotificationService",
        Client,
        Unavailable,
        &["CanPromptOptInAsync", "PromptOptIn"],
    ),
    ("GamePassService", Either, Unavailable, &["PlayerHasPass"]),
    (
        "GenerationService",
        Server,
        Unavailable,
        &["GenerateMeshAsync"],
    ),
    (
        "GenerationService",
        Client,
        Unavailable,
        &["LoadGeneratedMeshAsync"],
    ),
    (
        "GenerationService",
        Either,
        Unavailable,
        &["GenerateModelAsync", "SegmentMeshAsync"],
    ),
    (
        "GroupService",
        Either,
        Unavailable,
        &[
            "GetAlliesAsync",
            "GetEnemiesAsync",
            "GetGroupInfoAsync",
            "GetGroupsAsync",
            "GetRolesInGroupAsync",
            "PromptJoinAsync",
        ],
    ),
    ("MLService", Either, Unavailable, &["CreateSessionAsync"]),
    (
        "MarketplaceService",
        Either,
        Unavailable,
        &[
            "GetDeveloperProductsAsync",
            "GetProductInfo",
            "GetProductInfoAsync",
            "GetRobloxSubscriptionDetailsAsync",
            "GetUserSubscriptionStatusAsync",
            "GetUsersPriceLevelsAsync",
            "OpenShop",
            "PlayerOwnsBundle",
            "PlayerOwnsBundleAsync",
            "PromptBundlePurchase",
            "PromptCancelSubscription",
            "PromptGamePassPurchase",
            "PromptPremiumPurchase",
            "PromptProductPurchase",
            "PromptPurchase",
            "PromptRobloxSubscriptionPurchase",
            "PromptSubscriptionPurchase",
            "PromptVIPServerPurchase",
            "RankProductsAsync",
            "RecommendTopProductsAsync",
        ],
    ),
    (
        "MarketplaceService",
        Client,
        Unavailable,
        &["GetSubscriptionProductInfoAsync"],
    ),
    (
        "MarketplaceService",
        Server,
        Unavailable,
        &[
            "GetUserSubscriptionDetailsAsync",
            "GetUserSubscriptionPaymentHistoryAsync",
            "PromptBulkPurchase",
            "PromptRobuxTransferAsync",
        ],
    ),
    (
        "ModerationService",
        Server,
        Unavailable,
        &["CreateReviewableContentAsync"],
    ),
    ("OpenCloudService", Server, Unavailable, &["InvokeAsync"]),
    (
        "PointsService",
        Either,
        Unavailable,
        &[
            "AwardPoints",
            "GetAwardablePoints",
            "GetGamePointBalance",
            "GetPointBalance",
        ],
    ),
    (
        "PolicyService",
        Server,
        Unavailable,
        &["CanViewBrandProjectAsync"],
    ),
    (
        "RecommendationService",
        Client,
        Dropped,
        &["LogActionEvent", "LogImpressionEvent", "LogPreferenceEvent"],
    ),
    (
        "RecommendationService",
        Either,
        Unavailable,
        &["GenerateItemListAsync", "RemoveItemAsync"],
    ),
    (
        "RecommendationService",
        Server,
        Unavailable,
        &[
            "GetRecommendationItemAsync",
            "RegisterItemAsync",
            "UpdateItemAsync",
        ],
    ),
    (
        "SocialService",
        Either,
        Unavailable,
        &[
            "CanSendCallInviteAsync",
            "CanSendGameInviteAsync",
            "GetEventRsvpStatusAsync",
            "GetExperienceEventAsync",
            "GetPartyAsync",
            "GetUpcomingExperienceEventsAsync",
            "PromptFeedbackSubmissionAsync",
            "PromptGameInvite",
            "PromptPhoneBook",
            "PromptRsvpToEventAsync",
        ],
    ),
    (
        "SocialService",
        Server,
        Unavailable,
        &["PromptLinkSharing", "PromptLinkSharingAsync"],
    ),
    (
        "SocialService",
        Either,
        Dropped,
        &["HideSelfView", "ShowSelfView"],
    ),
    (
        "TeleportService",
        Either,
        Unavailable,
        &[
            "GetPlayerPlaceInstanceAsync",
            "PromptExperienceDetailsAsync",
            "ReserveServer",
            "ReserveServerAsync",
            "Teleport",
            "TeleportAsync",
            "TeleportPartyAsync",
            "TeleportToPlaceInstance",
            "TeleportToPrivateServer",
            "TeleportToSpawnByName",
        ],
    ),
    (
        "UserService",
        Server,
        Unavailable,
        &["GetUserFromGlobalUserIdAsync"],
    ),
];

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("AdService", "CreateAdRewardFromDevProductId") => create_ad_reward,
        ("AdService", "GetAdAvailabilityNowAsync") => ad_availability,
        ("AdService", "ShowRewardedVideoAdAsync") => show_rewarded_ad,
        ("AnalyticsService", "GetPlayerSegmentsAsync") => player_segments,
        ("BadgeService", "IsLegal") => is_legal,
        ("CaptureService", "ReadCapturesFromGalleryAsync") => {
            |l, _, a| gallery_needs_permission(l, a, "ReadCapturesFromGalleryResult")
        }
        ("CaptureService", "StartUploadCaptureAsync" | "UploadCaptureAsync") => {
            |l, _, a| gallery_needs_permission(l, a, "UploadCaptureResult")
        }
        ("CaptureService", "StartVideoCaptureAsync") => start_video_capture,
        ("CaptureService", "TakeScreenshotCaptureAsync") => take_screenshot,
        ("MarketplaceService", "BindReceiptHandler") => bind_receipt_handler,
        ("ModerationService", "BindReviewableContentEventProcessor") => bind_review_processor,
        ("ModerationService", "CreateReviewableContentKey") => reviewable_content_key,
        ("OpenCloudService", "GetApiV1") => |_, _, _| Err(ScriptError("API is not enabled".into())),
        ("SocialService", "GetPlayersByPartyId") => players_by_party,
        _ => return group(owner, name).map(|_| answer as RawMethod),
    })
}

fn group(owner: &str, name: &str) -> Option<&'static Group> {
    METHODS
        .iter()
        .find(|(class, _, _, names)| *class == owner && names.contains(&name))
}

fn member(a: &Args) -> String {
    let (owner, name) = a.member();
    format!("{owner}:{name}")
}

fn check(lua: &Lua, a: &Args, side: Side) -> ApiResult<()> {
    a.check_declared(lua)?;
    require_side(lua, side, &member(a))
}

fn answer(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (owner, name) = a.member();
    let ignore = || {
        with_world(lua, |w| w.count_inert(format!("{owner}.{name}")));
        Outcome::ret(lua, ())
    };
    if caller_is_core(lua) {
        return ignore();
    }
    let &(_, side, answer, _) = group(owner, name).expect("a listed method");
    check(lua, a, side)?;
    match answer {
        Unavailable => Err(unavailable(&member(a))),
        NoCapture => Err(ScriptError(format!(
            "{} needs Roblox's screen capture, which Rook does not have",
            member(a)
        ))),
        Dropped => ignore(),
    }
}

#[derive(Debug, Clone, Copy)]
struct AdReward(f64);

impl UserData for AdReward {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "AdReward");
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(MetaMethod::Eq, |_, this, other: AnyUserData| {
            Ok(other
                .borrow::<AdReward>()
                .is_ok_and(|other| other.0 == this.0))
        });
        m.add_meta_method(
            MetaMethod::NewIndex,
            |_, _, (key, _): (LuaValue, LuaValue)| {
                Err::<(), _>(not_a_member(&key, "AdReward", Wording::Plain))
            },
        );
        add_unknown(m, "AdReward", Wording::Quoted);
    }
}

fn create_ad_reward(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    Outcome::ret(lua, lua.create_userdata(AdReward(a.number(0)?))?)
}

fn ad_availability(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    check(lua, a, Client)?;
    let result = lua.create_table()?;
    result.set(
        "AdAvailabilityResult",
        named_item(lua, "AdAvailabilityResult", "NoFill")?,
    )?;
    Outcome::ret(lua, result)
}

fn show_rewarded_ad(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    check(lua, a, Server)?;
    Outcome::ret(lua, named_item(lua, "ShowAdResult", "AdNotReady")?)
}

fn named_item(lua: &Lua, enum_name: &str, item: &str) -> ApiResult<LuaValue> {
    let value = rook_reflection::database()
        .enum_by_name(enum_name)
        .and_then(|e| e.items.iter().find(|(name, _)| *name == item))
        .map(|(_, value)| *value)
        .ok_or_else(|| ScriptError(format!("Unknown item Enum.{enum_name}.{item}")))?;
    Ok(enum_item(lua, enum_name, value)?)
}

fn player_segments(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    check(lua, a, Server)?;
    if a.object_of(lua, 0, "Player")?.is_none() {
        return Err(ScriptError(
            "Parameter 1 must be Player in GetPlayerSegmentsAsync.".into(),
        ));
    }
    let segments = lua.create_table()?;
    segments.set("HasData", false)?;
    for (field, enum_name) in [
        ("ActivePayerStatus", "ActivePayerStatus"),
        ("WhenUserFirstPlayed", "WhenUserFirstPlayed"),
        ("PlatformSpenderStatus", "PlayerPlatformSpenderStatus"),
        ("ExperienceActivationStatus", "ExperienceActivationStatus"),
        ("EngagementLevel", "EngagementLevel"),
        ("PlatformActivationStatus", "PlayerPlatformActivationStatus"),
        ("UserNewReturningStatus", "UserNewReturningStatus"),
        ("UserAcquisitionSource", "UserAcquisitionSource"),
    ] {
        segments.set(field, named_item(lua, enum_name, "Unknown")?)?;
    }
    Outcome::ret(lua, segments)
}

fn is_legal(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    Outcome::ret(lua, true)
}

fn gallery_needs_permission(lua: &Lua, a: &Args, result: &str) -> ApiResult<Outcome> {
    check(lua, a, Client)?;
    Outcome::ret(
        lua,
        (named_item(lua, result, "NeedPermission")?, LuaValue::Nil),
    )
}

fn start_video_capture(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    check(lua, a, Client)?;
    Outcome::ret(
        lua,
        named_item(lua, "VideoCaptureStartedResult", "NoDeviceSupport")?,
    )
}

fn take_screenshot(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    check(lua, a, Client)?;
    let func = a.function(0)?;
    let result = named_item(lua, "ScreenshotCaptureResult", "NoDeviceSupport")?;
    with_world(lua, |w| {
        w.scheduler.defer(Job::Call {
            func,
            args: vec![result, LuaValue::Nil],
            legacy_since: None,
        });
    });
    Outcome::ret(lua, ())
}

#[derive(Debug)]
struct ReceiptHandler {
    kind: u32,
    products: Option<Vec<i64>>,
    active: Rc<Cell<bool>>,
}

#[derive(Debug, Clone, Default)]
struct ReceiptHandlers(Rc<RefCell<Vec<ReceiptHandler>>>);

impl UserData for ReceiptHandlers {}

const RECEIPT_HANDLERS: &str = "rook.receipt_handlers";
const DEVELOPER_PRODUCT: u32 = 0;

fn receipt_handlers(lua: &Lua) -> ApiResult<ReceiptHandlers> {
    if let Some(state) = lua.named_registry_value::<Option<AnyUserData>>(RECEIPT_HANDLERS)? {
        return Ok(state.borrow::<ReceiptHandlers>()?.clone());
    }
    let state = ReceiptHandlers::default();
    lua.set_named_registry_value(RECEIPT_HANDLERS, lua.create_userdata(state.clone())?)?;
    Ok(state)
}

fn connection(lua: &Lua, active: Rc<Cell<bool>>) -> ApiResult<Outcome> {
    let connection = SignalConnection::new(active, Rc::new(|| ()));
    Outcome::ret(lua, lua.create_userdata(connection)?)
}

fn bind_receipt_handler(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    let kind = a.enum_value(lua, 0, "ReceiptType")?;
    let kind_name = item_name(lua, a.get(0), "ReceiptType").unwrap_or_default();
    let refuse = |why: String| ScriptError(format!("{}: {why}", member(a)));
    let products = match a.get(2) {
        LuaValue::Table(filter) => Some(
            filter
                .sequence_values::<LuaValue>()
                .map(|v| {
                    let v = v?;
                    number_of(&v)
                        .map(|n| n as i64)
                        .ok_or_else(|| cast_error(&v, "int64"))
                })
                .collect::<ApiResult<Vec<i64>>>()?,
        ),
        _ => None,
    };
    if products.is_some() && kind != DEVELOPER_PRODUCT {
        return Err(refuse(format!("{kind_name} takes no filter")));
    }
    let handlers = receipt_handlers(lua)?;
    let mut handlers = handlers.0.borrow_mut();
    handlers.retain(|h| h.active.get());
    for bound in handlers.iter().filter(|h| h.kind == kind) {
        let taken = format!("a handler is already bound for {kind_name}");
        match (&bound.products, &products) {
            (None, None) => return Err(refuse(taken)),
            (Some(theirs), Some(ours)) => {
                if let Some(id) = ours.iter().find(|id| theirs.contains(id)) {
                    return Err(refuse(format!("{taken} {id}")));
                }
            }
            _ => {}
        }
    }
    let active = Rc::new(Cell::new(true));
    handlers.push(ReceiptHandler {
        kind,
        products,
        active: active.clone(),
    });
    connection(lua, active)
}

fn bind_review_processor(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    check(lua, a, Server)?;
    connection(lua, Rc::new(Cell::new(true)))
}

fn reviewable_content_key(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    Err(ScriptError(format!(
        "{}: the content is not a capture",
        member(a)
    )))
}

fn players_by_party(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let party = a.string(0)?;
    if !caller_is_core(lua) && with_world(lua, |w| w.is_client) {
        return Err(ScriptError(format!(
            "{} Must be called from a server script.",
            member(a)
        )));
    }
    if party.is_empty() {
        return ret_instances(lua, &[]);
    }
    let members = with_world(lua, |w| {
        let Some(players) = w.dom.find_service("Players") else {
            return Vec::new();
        };
        let mut members = players_of(w, players);
        members.retain(|&p| w.dom.string_property(p, "PartyId").as_deref() == Some(&*party));
        members
    });
    ret_instances(lua, &members)
}
