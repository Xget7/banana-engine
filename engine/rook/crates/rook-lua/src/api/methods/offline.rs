use mlua::Lua;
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
