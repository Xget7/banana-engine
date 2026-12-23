use mlua::Lua;
use rook_dom::InstanceId;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Either,
    Server,
    Client,
}

const METHODS: [(&str, &str, Side); 17] = [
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
    ("VoiceChatService", "GetChatGroupsAsync", Side::Server),
];

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if (owner, name) == ("AvatarCreationService", "PrepareAvatarForPreviewAsync") {
        return Some(prepare_avatar);
    }
    if (owner, name) == ("VoiceChatService", "IsVoiceEnabledForUserIdAsync") {
        return Some(is_voice_enabled);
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
    Err(ScriptError(format!(
        "{member} can only be called on the {wanted}"
    )))
}

pub(super) fn unavailable(member: &str) -> ScriptError {
    ScriptError(format!(
        "{member} requires Roblox web services and is not available offline"
    ))
}

fn web_service(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    let (owner, name) = a.member();
    let member = format!("{owner}:{name}");
    let side = METHODS
        .iter()
        .find(|&&(class, method, _)| (class, method) == (owner, name))
        .map_or(Side::Either, |&(.., side)| side);
    require_side(lua, side, &member)?;
    Err(unavailable(&member))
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
    Err(ScriptError(format!(
        "{member} is not implemented in Rook yet"
    )))
}

fn is_voice_enabled(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user_id = a.user_id(0)?;
    let member = "VoiceChatService:IsVoiceEnabledForUserIdAsync";
    let (known, whose) = with_world(lua, |w| {
        let dom = &w.dom;
        let players = dom.find_service("Players");
        let is_user = |id| dom.number_property(id, "UserId").map(|n| n as i64) == Some(user_id);
        if w.is_client {
            let local = players.and_then(|p| dom.ref_property(p, "LocalPlayer"));
            (local.is_some_and(is_user), "not the local player")
        } else {
            let here = players.is_some_and(|p| dom.children(p).iter().copied().any(is_user));
            (here, "not in this server")
        }
    });
    if !known {
        return Err(ScriptError(format!("{member}: user {user_id} is {whose}")));
    }
    Err(unavailable(member))
}
