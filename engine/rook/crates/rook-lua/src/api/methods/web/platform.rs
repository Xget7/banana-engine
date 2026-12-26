use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mlua::{
    AnyUserData, Lua, MetaMethod, UserData, UserDataFields, UserDataMethods, Value as LuaValue,
};
use rook_dom::InstanceId;

use super::capture;
use super::http::random_uuid;
use super::storage_connection::SignalConnection;
use crate::api::methods::characters::players_of;
use crate::api::methods::offline::{Side, require_side, unavailable};
use crate::api::methods::{RawMethod, ret_instances};
use crate::api::scripts::caller_is_core;
use crate::runtime::ctx::args::{Args, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::enums::{LEnumItem, enum_item};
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
        Either,
        Dropped,
        &[
            "FireCustomEvent",
            "FireEvent",
            "FireInGameEconomyEvent",
            "FireLogEvent",
            "FirePlayerProgressionEvent",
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
        "BadgeService",
        Either,
        Unavailable,
        &[
            "AwardBadge",
            "AwardBadgeAsync",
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
    ("CaptureService", Either, Dropped, &["StopVideoCapture"]),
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
        &["AwardPoints", "GetGamePointBalance", "GetPointBalance"],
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
            "PromptExperienceDetailsAsync",
            "Teleport",
            "TeleportToPlaceInstance",
            "TeleportToSpawnByName",
        ],
    ),
    (
        "TeleportService",
        Server,
        Unavailable,
        &[
            "GetPlayerPlaceInstanceAsync",
            "ReserveServer",
            "ReserveServerAsync",
            "TeleportAsync",
            "TeleportPartyAsync",
            "TeleportToPrivateServer",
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
        ("BadgeService", "AwardBadge" | "AwardBadgeAsync") => award_badge,
        ("CaptureService", "CheckUploadCaptureStatusAsync") => upload_status,
        ("CommerceService", "GetCommerceProductInfoAsync") => commerce_product,
        ("CommerceService", "UserEligibleForRealWorldCommerceAsync") => |_, _, _| {
            Err(ScriptError(
                "UserEligibleForRealWorldCommerceAsync is not enabled".into(),
            ))
        },
        ("MLService", "CreateSessionAsync") => ml_session,
        ("RecommendationService", "LogActionEvent" | "LogImpressionEvent") => item_event,
        ("SocialService", "CanSendCallInviteAsync" | "CanSendGameInviteAsync") => can_invite,
        ("SocialService", "PromptGameInvite") => prompt_game_invite,
        ("TeleportService", "Teleport" | "TeleportToSpawnByName") => teleport,
        ("TeleportService", "TeleportToPlaceInstance") => teleport_to_instance,
        ("TeleportService", "TeleportAsync" | "TeleportPartyAsync" | "TeleportToPrivateServer") => {
            teleport_from_server
        }
        ("TeleportService", "ReserveServer" | "ReserveServerAsync") => reserve_server,
        ("BadgeService", "IsLegal") => is_legal,
        ("CaptureService", "ReadCapturesFromGalleryAsync") => {
            |l, _, a| gallery_needs_permission(l, a, Either, "ReadCapturesFromGalleryResult")
        }
        ("CaptureService", "StartUploadCaptureAsync" | "UploadCaptureAsync") => {
            |l, _, a| gallery_needs_permission(l, a, Client, "UploadCaptureResult")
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

fn ignore(lua: &Lua, a: &Args) -> ApiResult<Outcome> {
    let (owner, name) = a.member();
    with_world(lua, |w| w.count_inert(format!("{owner}.{name}")));
    Outcome::ret(lua, ())
}

fn answer(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (owner, name) = a.member();
    if caller_is_core(lua) {
        return ignore(lua, a);
    }
    let &(_, side, answer, _) = group(owner, name).expect("a listed method");
    check(lua, a, side)?;
    match answer {
        Unavailable => Err(unavailable(&member(a))),
        NoCapture => Err(ScriptError(format!(
            "{} needs Roblox's screen capture, which Rook does not have",
            member(a)
        ))),
        Dropped => ignore(lua, a),
    }
}

fn award_badge(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if caller_is_core(lua) || !on_client(lua) {
        return answer(lua, this, a);
    }
    a.check_declared(lua)?;
    Outcome::ret(lua, false)
}

fn upload_status(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if caller_is_core(lua) || on_client(lua) {
        return answer(lua, this, a);
    }
    a.check_declared(lua)?;
    Err(ScriptError(
        "CheckUploadCaptureStatusAsync: Unexpected status code".into(),
    ))
}

fn commerce_product(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if matches!(a.get(0), LuaValue::Table(_) | LuaValue::UserData(_)) {
        return Err(ScriptError("Invalid commerceProductId".into()));
    }
    answer(lua, this, a)
}

fn ml_session(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    Err(ScriptError("MLService is not enabled".into()))
}

fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

fn item_event(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !caller_is_core(lua) {
        check(lua, a, Client)?;
        if !is_uuid(&a.string(1)?) {
            return Err(ScriptError(
                "itemId is not a UUID, please provide the itemId returned from \
                 RegisterItemAsync or GenerateItemListAsync"
                    .into(),
            ));
        }
    }
    answer(lua, this, a)
}

fn is_local_player(lua: &Lua, id: InstanceId) -> bool {
    with_world(lua, |w| {
        w.dom
            .find_service("Players")
            .and_then(|players| w.dom.ref_property(players, "LocalPlayer"))
            == Some(id)
    })
}

fn can_invite(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if caller_is_core(lua) {
        return ignore(lua, a);
    }
    a.check_declared(lua)?;
    if on_client(lua) {
        if a.object(0)?.is_some_and(|who| !is_local_player(lua, who)) {
            return Err(ScriptError(format!(
                "{} Must prompt the LocalPlayer when called from a local script.",
                member(a)
            )));
        }
    } else if a.member().1 == "CanSendGameInviteAsync" {
        return Err(ScriptError(format!(
            "{} Must be called from a local script.",
            member(a)
        )));
    }
    answer(lua, this, a)
}

fn prompt_game_invite(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !caller_is_core(lua) {
        a.check_declared(lua)?;
        let not_a_player = a
            .object(0)?
            .is_some_and(|who| !with_world(lua, |w| w.dom.is_a(who, "Player")));
        if not_a_player {
            return Err(ScriptError(format!(
                "{} First argument should be a Player instance.",
                member(a)
            )));
        }
    }
    answer(lua, this, a)
}

const INVALID_PLACE: &str = "Cannot teleport to invalid place id. Aborting teleport.";

fn teleport(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if caller_is_core(lua) {
        return ignore(lua, a);
    }
    a.check_declared(lua)?;
    if a.number(0)? != 0.0 {
        return answer(lua, this, a);
    }
    if on_client(lua) {
        return Err(ScriptError(INVALID_PLACE.into()));
    }
    ignore(lua, a)
}

fn teleport_to_instance(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !caller_is_core(lua) {
        a.check_declared(lua)?;
        if a.string(1)?.is_empty() {
            return Err(ScriptError(
                "Cannot teleport to empty instance id. Aborting teleport.".into(),
            ));
        }
    }
    answer(lua, this, a)
}

fn teleport_from_server(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !caller_is_core(lua) {
        check(lua, a, Server)?;
        if a.number(0)? == 0.0 {
            return Err(ScriptError("Invalid placeId.".into()));
        }
    }
    answer(lua, this, a)
}

fn reserve_server(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if caller_is_core(lua) {
        return ignore(lua, a);
    }
    check(lua, a, Server)?;
    if a.number(0)? != 0.0 {
        return answer(lua, this, a);
    }
    Outcome::ret(lua, (random_uuid(lua)?, ""))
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
        m.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!(
                "AdReward {{ type = DevProduct, productId = {} }}",
                this.0
            ))
        });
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

pub(super) fn named_item(lua: &Lua, enum_name: &str, item: &str) -> ApiResult<LuaValue> {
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

fn gallery_needs_permission(lua: &Lua, a: &Args, side: Side, result: &str) -> ApiResult<Outcome> {
    check(lua, a, side)?;
    let refused = named_item(lua, result, "NeedPermission")?;
    if !on_client(lua) {
        return Outcome::ret(lua, refused);
    }
    Outcome::ret(lua, (refused, LuaValue::Nil))
}

fn on_client(lua: &Lua) -> bool {
    with_world(lua, |w| w.is_client)
}

fn start_video_capture(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    if !on_client(lua) {
        return Ok(Outcome::Yield);
    }
    Outcome::ret(
        lua,
        named_item(lua, "VideoCaptureStartedResult", "NoDeviceSupport")?,
    )
}

fn take_screenshot(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    let func = a.function(0)?;
    if !on_client(lua) {
        return Outcome::ret(lua, ());
    }
    let mode = screen_gui(a.get(1))?;
    let unanswered = with_world(lua, |w| match mode {
        Some(screen_gui) if w.captures.enabled => {
            w.captures.request(func, screen_gui);
            None
        }
        _ => Some(func),
    });
    if let Some(func) = unanswered {
        capture::answer(lua, func, LuaValue::Nil)?;
    }
    Outcome::ret(lua, ())
}

fn screen_gui(params: &LuaValue) -> mlua::Result<Option<bool>> {
    let params = match params {
        LuaValue::Nil => return Ok(Some(false)),
        LuaValue::Table(params) => params,
        _ => return Ok(None),
    };
    let mut mode = None;
    for pair in params.pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair?;
        let named = matches!(&key, LuaValue::String(key) if key.to_str()? == "UICaptureMode");
        let item = match &value {
            LuaValue::UserData(value) => value.borrow::<LEnumItem>().ok().map(|item| *item),
            _ => None,
        };
        mode = match item.filter(|i| named && i.enum_name() == "UICaptureMode") {
            Some(item) if item.name() == "None" => Some(false),
            Some(item) if item.name() == "All" => Some(true),
            _ => return Ok(None),
        };
    }
    Ok(mode)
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
    if !caller_is_core(lua) {
        require_side(lua, Server, &member(a))?;
    }
    let refuse = |why: &str| ScriptError(format!("BindReceiptHandler: {why}"));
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
        return Err(refuse(
            "filters are not supported for RobuxTransfer receipt types",
        ));
    }
    let handlers = receipt_handlers(lua)?;
    let mut handlers = handlers.0.borrow_mut();
    handlers.retain(|h| h.active.get());
    for bound in handlers.iter().filter(|h| h.kind == kind) {
        match (&bound.products, &products) {
            (None, None) => {
                return Err(refuse(
                    "a catch-all handler is already registered for this ReceiptType",
                ));
            }
            (Some(theirs), Some(ours)) if ours.iter().any(|id| theirs.contains(id)) => {
                return Err(refuse(
                    "a handler is already registered for this ReceiptType and ProductId",
                ));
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
    Err(ScriptError("Unsupported content format".into()))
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
