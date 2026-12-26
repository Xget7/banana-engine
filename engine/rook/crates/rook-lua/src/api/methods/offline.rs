use mlua::{Lua, Value as LuaValue};
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::Value;

use super::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Either,
    Server,
    Client,
}

const SIDE_TEXTS: &[(&str, &str)] = &[
    (
        "AvatarCreationService:LoadAvatar2DPreviewAsync",
        "AvatarCreationService:LoadAvatarPreviewImageAsync should only be called on the client.",
    ),
    (
        "AdService:GetAdAvailabilityNowAsync",
        "Local player is not available",
    ),
    (
        "AdService:RegisterAdOpportunityAsync",
        "RegisterAdOpportunityAsync can only be called from the client.",
    ),
    (
        "AdService:RegisterDisclosureButton",
        "RegisterDisclosureButton may only be called on the client",
    ),
    (
        "AdService:RegisterImpressionSource",
        "RegisterImpressionSource may only be called on the client",
    ),
    (
        "CaptureService:CaptureScreenshot",
        "CaptureScreenshot can only be called on the client",
    ),
    (
        "CaptureService:PromptCaptureGalleryPermissionAsync",
        "PromptCaptureGalleryPermissionAsync can only be called on the client",
    ),
    (
        "CaptureService:PromptSaveCapturesToGallery",
        "PromptSaveCapturesToGallery can only be called on the client",
    ),
    (
        "CaptureService:PromptShareCapture",
        "PromptShareCapture can only be called on the client",
    ),
    (
        "ExperienceNotificationService:CanPromptOptInAsync",
        "ExperienceNotificationService:CanPromptOptInAsync can only be executed by a local script",
    ),
    (
        "ExperienceNotificationService:PromptOptIn",
        "ExperienceNotificationService:PromptOptIn can only be executed by a local script",
    ),
    (
        "GenerationService:LoadGeneratedMeshAsync",
        "loadGeneratedMeshAsync can currently only be called from the client",
    ),
    (
        "MarketplaceService:BindReceiptHandler",
        "BindReceiptHandler can only be called from the server",
    ),
    (
        "MarketplaceService:GetSubscriptionProductInfoAsync",
        "Can only call GetSubscriptionProductInfoAsync from Script with RunContext = Client",
    ),
    (
        "ModerationService:BindReviewableContentEventProcessor",
        "BindReviewableContentEventProcessor() may only be called on the server",
    ),
    (
        "ModerationService:CreateReviewableContentAsync",
        "CreateReviewableContentAsync() can only be called on the server",
    ),
    (
        "OpenCloudService:InvokeAsync",
        "InvokeAsync should only be called from the server.",
    ),
    (
        "RecommendationService:GetRecommendationItemAsync",
        "GetRecommendationItemAsync must run as Server Script.",
    ),
    (
        "RecommendationService:RegisterItemAsync",
        "RegisterItemAsync must run as Server Script.",
    ),
    (
        "RecommendationService:UpdateItemAsync",
        "UpdateItemAsync must run as Server Script.",
    ),
    (
        "RecommendationService:LogActionEvent",
        "LogImpressionEvent should only be called with Client Run Context",
    ),
    (
        "RecommendationService:LogImpressionEvent",
        "LogImpressionEvent should only be called with Client Run Context",
    ),
    (
        "RecommendationService:LogPreferenceEvent",
        "LogPreferenceEvent should only be called with Client Run Context",
    ),
    (
        "TeleportService:GetPlayerPlaceInstanceAsync",
        "TeleportService::GetPlayerPlaceInstanceAsync can only be called from the server.",
    ),
    (
        "TeleportService:ReserveServer",
        "TeleportService:ReserveServer can only be called by the server.",
    ),
    (
        "TeleportService:ReserveServerAsync",
        "TeleportService:ReserveServer can only be called by the server.",
    ),
    (
        "TeleportService:TeleportAsync",
        "TeleportUnknown must be called from a Server",
    ),
    (
        "TeleportService:TeleportPartyAsync",
        "TeleportPartyAsync must be called from a Server",
    ),
    (
        "TeleportService:TeleportToPrivateServer",
        "TeleportToPrivateServer can only be called from the server",
    ),
    (
        "UserService:GetUserFromGlobalUserIdAsync",
        "UserService: GetUserFromGlobalUserIdAsync can only be called from the server",
    ),
    (
        "StudioTestService:AddPlayers",
        "AddPlayers: can only be called from the server DataModel of a running Studio test session",
    ),
    (
        "StudioTestService:EndTest",
        "EndTest: can only be called from the server DataModel of a running Studio play session",
    ),
];

const METHODS: [(&str, &str, Side); 16] = [
    (
        "AvatarCreationService",
        "AutoSetupAvatarAsync",
        Side::Either,
    ),
    (
        "AvatarCreationService",
        "GenerateAvatar2DPreviewAsync",
        Side::Server,
    ),
    ("AvatarCreationService", "GenerateAvatarAsync", Side::Server),
    (
        "AvatarCreationService",
        "GetBatchTokenDetailsAsync",
        Side::Either,
    ),
    ("AvatarCreationService", "GetValidationRules", Side::Either),
    (
        "AvatarCreationService",
        "LoadAvatar2DPreviewAsync",
        Side::Client,
    ),
    (
        "AvatarCreationService",
        "LoadGeneratedAvatarAsync",
        Side::Either,
    ),
    (
        "AvatarCreationService",
        "PromptCreateAvatarAssetAsync",
        Side::Either,
    ),
    (
        "AvatarCreationService",
        "PromptCreateAvatarAsync",
        Side::Either,
    ),
    (
        "AvatarCreationService",
        "PromptCreateMakeupAsync",
        Side::Server,
    ),
    (
        "AvatarCreationService",
        "PromptSelectAvatarGenerationImageAsync",
        Side::Server,
    ),
    (
        "AvatarCreationService",
        "RequestAvatarGenerationSessionAsync",
        Side::Server,
    ),
    (
        "AvatarCreationService",
        "ValidateUGCAccessoryAsync",
        Side::Either,
    ),
    (
        "AvatarCreationService",
        "ValidateUGCBodyPartAsync",
        Side::Either,
    ),
    (
        "AvatarCreationService",
        "ValidateUGCFullBodyAsync",
        Side::Either,
    ),
    ("TextGenerator", "GenerateTextAsync", Side::Either),
];

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if (owner, name) == ("AvatarCreationService", "PrepareAvatarForPreviewAsync") {
        return Some(prepare_avatar);
    }
    if (owner, name) == ("VoiceChatService", "IsVoiceEnabledForUserIdAsync") {
        return Some(is_voice_enabled);
    }
    if (owner, name) == ("VoiceChatService", "GetChatGroupsAsync") {
        return Some(chat_groups);
    }
    if (owner, name) == ("PointsService", "GetAwardablePoints") {
        return Some(|lua, _, _| Outcome::ret(lua, f64::from(i32::MAX)));
    }
    METHODS
        .iter()
        .any(|&(class, method, _)| (class, method) == (owner, name))
        .then_some(web_service as RawMethod)
}

pub(super) fn require_side(lua: &Lua, side: Side, member: &str) -> ApiResult<()> {
    let is_client = with_world(lua, |w| w.is_client);
    let wanted = match side {
        Side::Server if is_client => "server",
        Side::Client if !is_client => "client",
        _ => return Ok(()),
    };
    Err(ScriptError(
        SIDE_TEXTS
            .iter()
            .find(|&&(listed, _)| listed == member)
            .map_or_else(
                || format!("{member} can only be called on the {wanted}"),
                |&(_, text)| text.to_owned(),
            ),
    ))
}

pub(super) fn unavailable(member: &str) -> ScriptError {
    ScriptError(format!(
        "{member} requires Roblox web services and is not available offline"
    ))
}

fn web_service(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (owner, name) = a.member();
    if name.starts_with("ValidateUGC") && a.get(0).is_nil() && a.get(1).is_nil() {
        return Err(a.missing(1));
    }
    a.check_declared(lua)?;
    let member = format!("{owner}:{name}");
    let side = METHODS
        .iter()
        .find(|&&(class, method, _)| (class, method) == (owner, name))
        .map_or(Side::Either, |&(.., side)| side);
    require_side(lua, side, &member)?;
    let client = with_world(lua, |w| w.is_client);
    Err(match name {
        "LoadAvatar2DPreviewAsync" | "LoadGeneratedAvatarAsync" if client => {
            ScriptError("Unexpected Error.".into())
        }
        "LoadGeneratedAvatarAsync" => ScriptError("Unable to find id.".into()),
        _ => unavailable(&member),
    })
}

fn chat_groups(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    match a.get(0) {
        LuaValue::Nil => Err(a.missing(0)),
        LuaValue::Table(_) => Err(ScriptError(
            "VoiceChatService:GetChatGroupsAsync is disabled.".into(),
        )),
        _ => Err(ScriptError("Unable to cast value to Objects".into())),
    }
}

fn prepare_avatar(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let model = a.instance(0)?;
    let member = "AvatarCreationService:PrepareAvatarForPreviewAsync";
    let (is_model, has_humanoid, has_root) = with_world(lua, |w| {
        (
            w.dom.is_a(model, "Model"),
            w.dom.find_first_child_of_class(model, "Humanoid").is_some(),
            w.dom
                .find_first_child(model, "HumanoidRootPart", false)
                .is_some_and(|root| w.dom.is_a(root, "BasePart")),
        )
    });
    if !is_model {
        return Err(ScriptError(
            "Argument 1 is invalid: expected 'Model' instance type".into(),
        ));
    }
    if !has_humanoid {
        return Err(ScriptError(format!(
            "{member} - Humanoid not found in model."
        )));
    }
    if !has_root {
        return Err(ScriptError("Humanoid has no HumanoidRootPart.".into()));
    }
    mutate(lua, |w| separate_parts(&mut w.dom, model))?;
    Outcome::ret(lua, ())
}

fn preview_pairs() -> Vec<(String, String)> {
    let mut pairs = vec![
        ("Head".to_owned(), "HumanoidRootPart".to_owned()),
        ("UpperTorso".to_owned(), "HumanoidRootPart".to_owned()),
    ];
    for side in ["Left", "Right"] {
        let of = |limb: &str| format!("{side}{limb}");
        pairs.extend([
            ("Head".to_owned(), of("UpperArm")),
            ("LowerTorso".to_owned(), of("UpperArm")),
            ("UpperTorso".to_owned(), of("LowerArm")),
            (of("UpperArm"), of("Hand")),
            ("UpperTorso".to_owned(), of("UpperLeg")),
            ("UpperTorso".to_owned(), of("LowerLeg")),
            ("LowerTorso".to_owned(), of("LowerLeg")),
            (of("UpperLeg"), of("Foot")),
        ]);
    }
    pairs.push(("LeftUpperLeg".to_owned(), "RightUpperLeg".to_owned()));
    pairs
}

fn separate_parts(dom: &mut Dom, model: InstanceId) -> Result<(), DomError> {
    for (first, second) in preview_pairs() {
        let part = |name: &str| {
            dom.find_first_child(model, name, false)
                .filter(|&child| dom.is_a(child, "BasePart"))
        };
        let (Some(part0), Some(part1)) = (part(&first), part(&second)) else {
            continue;
        };
        let name = format!("{second}NoCollision");
        let kept = dom.children(part0).iter().copied().find(|&child| {
            dom.class_name(child) == "NoCollisionConstraint" && dom.name(child) == name
        });
        let constraint = match kept {
            Some(constraint) => constraint,
            None => {
                let constraint = dom.create_by_name("NoCollisionConstraint")?;
                dom.set_name(constraint, name)?;
                constraint
            }
        };
        for (property, part) in [("Part0", part0), ("Part1", part1)] {
            if dom.ref_property(constraint, property) != Some(part) {
                dom.set_property_by_name(constraint, property, Value::Ref(Some(part.to_ref())))?;
            }
        }
        if kept.is_none() {
            dom.set_parent(constraint, Some(part0))?;
        }
    }
    Ok(())
}

fn is_voice_enabled(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user_id = a.user_id(0)?;
    let member = "VoiceChatService:IsVoiceEnabledForUserIdAsync";
    let (known, why) = with_world(lua, |w| {
        let dom = &w.dom;
        let players = dom.find_service("Players");
        let is_user = |id| dom.number_property(id, "UserId").map(|n| n as i64) == Some(user_id);
        if w.is_client {
            let local = players.and_then(|p| dom.ref_property(p, "LocalPlayer"));
            (
                local.is_some_and(is_user),
                "cannot access eligibility info for other users",
            )
        } else {
            let here = players.is_some_and(|p| dom.children(p).iter().copied().any(is_user));
            (here, "the player must be connected to the current server")
        }
    });
    if !known {
        return Err(ScriptError(format!("{member}() {why}")));
    }
    Err(unavailable(member))
}
