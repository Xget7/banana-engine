use mlua::Lua;

use crate::runtime::ctx::{ApiResult, ScriptError, with_world};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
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

pub fn require_side(lua: &Lua, side: Side, member: &str) -> ApiResult<()> {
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

pub fn unavailable(member: &str) -> ScriptError {
    ScriptError(format!(
        "{member} requires Roblox web services and is not available offline"
    ))
}
