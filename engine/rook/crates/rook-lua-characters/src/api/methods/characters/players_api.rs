//! Players members beyond sessions: creating humanoid models from
//! descriptions/users, outfit descriptions, appearance, friends, profile
//! configuration and the ban API (docs/behavior/characters/rigs.md).

use crate::characters_area::AT;
use mlua::{Lua, MultiValue, Table, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::{CFrame, Value};
use serde_json::json;

use super::rigs::RigType;
use super::{appearance, description_parts, rigs};
use crate::api::instance::push_instance;
use crate::api::methods::mutate;
use crate::api::methods::web::pages;
use crate::api::methods::web::requests::{self as web, WebRequest};
use crate::runtime::ctx::args::{Args, cast_error};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

pub(super) fn unavailable(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    let (owner, name) = a.member();
    let class = with_world(lua, |w| {
        w.count_unimplemented(format!("{owner}.{name}"));
        w.dom.class_name(this).to_owned()
    });
    if crate::api::scripts::caller_is_core(lua) {
        return Outcome::ret(lua, ());
    }
    Err(ScriptError(format!(
        "{class}:{name} is not implemented in Rook yet"
    )))
}

pub(super) fn outfits(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    Err(ScriptError(if with_world(lua, |w| w.is_client) {
        "Permission must be obtained with PromptAllowInventoryReadAccess before calling this method"
            .into()
    } else {
        "This method can only be called on the client".into()
    }))
}

fn model_instance(lua: &Lua, model: InstanceId) -> Result<MultiValue, String> {
    let ud = push_instance(lua, model).map_err(|e| e.to_string())?;
    Ok(MultiValue::from_vec(vec![LuaValue::UserData(ud)]))
}

fn finish_model(dom: &mut rook_dom::Dom, model: InstanceId) -> Result<(), rook_dom::DomError> {
    if let Some(root) = super::root_part(dom, model) {
        rigs::place_at(dom, model, root, CFrame::IDENTITY)?;
        dom.set_property_by_name(model, "PrimaryPart", Value::Ref(Some(root.to_ref())))?;
    }
    Ok(())
}

fn model_from_avatar(lua: &Lua, avatar: &appearance::Avatar) -> Result<InstanceId, String> {
    let model = with_world(lua, |w| -> Result<InstanceId, rook_dom::DomError> {
        let model = rigs::build(w, RigType::R15)?;
        appearance::dress(&mut w.dom, model, avatar)?;
        super::body::upgrade_generated(w, model)?;
        finish_model(&mut w.dom, model)?;
        Ok(model)
    })
    .map_err(|e| e.to_string())?;
    Ok(model)
}

/// `Players:CreateHumanoidModelFromDescription(Async)`: builds the rig
/// synchronously, dresses it from the description and copies the
/// description under its Humanoid, applying nested descriptions. Remote
/// asset fetching for worn asset ids is not done here.
pub(super) fn create_from_description(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let description = a.instance(0)?;
    if !with_world(lua, |w| w.dom.is_a(description, "HumanoidDescription")) {
        return Err(ScriptError(
            "Argument 1 is invalid: expected 'HumanoidDescription' instance type".into(),
        ));
    }
    let rig_value = a.enum_value(lua, 1, "HumanoidRigType")?;
    let rig = match rig_value {
        1 => RigType::R15,
        _ => RigType::R6,
    };
    if !a.get(2).is_nil() {
        let _ = a.enum_value(lua, 2, "AssetTypeVerification")?;
    }
    let model = mutate(lua, |w| -> Result<InstanceId, rook_dom::DomError> {
        let model = rigs::build(w, rig)?;
        let avatar = appearance::read_description(&w.dom, description);
        appearance::dress(&mut w.dom, model, &avatar)?;
        if let Some(humanoid) = w.dom.find_first_child_of_class(model, "Humanoid") {
            if w.is_client {
                w.area[AT].looks.client_humanoids.insert(humanoid);
            }
            description_parts::replace_applied(
                &mut w.dom,
                &mut w.area[AT].looks.applied_children,
                humanoid,
                model,
                description,
                true,
            )?;
        }
        super::body::upgrade_generated(w, model)?;
        finish_model(&mut w.dom, model)?;
        Ok(model)
    })?;
    Outcome::ret(lua, push_instance(lua, model)?)
}

/// `Players:CreateHumanoidModelFromUserId(Async)`.
pub(super) fn create_from_user_id(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user = a.number(0)? as i64;
    let make = |lua: &Lua, avatar: &appearance::Avatar| -> Result<MultiValue, String> {
        let model = model_from_avatar(lua, avatar)?;
        model_instance(lua, model)
    };
    let Some(url) = web::url(lua, "avatar", &format!("/v1/users/{user}/avatar")) else {
        let avatar = appearance::Avatar::default();
        return Ok(Outcome::Return(make(lua, &avatar).map_err(ScriptError)?));
    };
    web::call(
        lua,
        WebRequest::get(url),
        Box::new(move |lua, answer| {
            let json = web::json(answer)?;
            let avatar = appearance::from_json(&json);
            make(lua, &avatar)
        }),
    )
}

/// `Players:GetHumanoidDescriptionFromOutfitId(Async)`: with no avatar
/// endpoint it fails as a failed web call; with one it reads
/// `GET /v1/outfits/{id}/details` (`scale` as the avatar API's `scales`).
pub(super) fn description_from_outfit_id(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let outfit = a.number(0)? as i64;
    let Some(url) = web::url(lua, "avatar", &format!("/v1/outfits/{outfit}/details")) else {
        return Err(ScriptError("HttpError: ConnectFail".into()));
    };
    web::call(
        lua,
        WebRequest::get(url),
        Box::new(move |lua, answer| {
            let json = web::json(answer)?;
            let avatar = appearance::from_json(&json);
            let description = appearance::description_from_avatar(lua, &avatar)?;
            model_instance(lua, description)
        }),
    )
}

/// `Players:GetCharacterAppearanceAsync(userId)`: a detached Model. Rook
/// does not fetch and load the avatar's asset models here; with no
/// endpoint the default look has no assets and returns an empty Model.
pub(super) fn character_appearance(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user = a.number(0)? as i64;
    let make = |lua: &Lua, _avatar: &appearance::Avatar| -> Result<MultiValue, String> {
        let model =
            with_world(lua, |w| w.dom.create_by_name("Model")).map_err(|e| e.to_string())?;
        model_instance(lua, model)
    };
    let Some(url) = web::url(lua, "avatar", &format!("/v1/users/{user}/avatar")) else {
        let avatar = appearance::Avatar::default();
        return Ok(Outcome::Return(make(lua, &avatar).map_err(ScriptError)?));
    };
    web::call(
        lua,
        WebRequest::get(url),
        Box::new(move |lua, answer| {
            let json = web::json(answer)?;
            let avatar = appearance::from_json(&json);
            make(lua, &avatar)
        }),
    )
}

/// `Players:GetFriendsAsync(userId)`: a FriendPages. Locally no session
/// player has friends, so the page is an empty finished page; with a
/// `friends` endpoint it reads `data` into `{Id, Username, DisplayName}`.
pub(super) fn friends(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user = a.number(0)? as i64;
    let Some(url) = web::url(lua, "friends", &format!("/v1/users/{user}/friends")) else {
        let page = pages::create_values(lua, "FriendPages", Vec::new(), 10)?;
        return Outcome::ret(lua, page);
    };
    web::call(
        lua,
        WebRequest::get(url),
        Box::new(move |lua, answer| {
            let json = web::json(answer)?;
            let entries = json["data"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|u| {
                    json!({
                        "Id": u["id"].as_i64().unwrap_or(0),
                        "Username": u["name"].as_str().unwrap_or(""),
                        "DisplayName": u["displayName"].as_str().unwrap_or(""),
                    })
                })
                .collect();
            let page = pages::create_values(lua, "FriendPages", entries, 10).map_err(|e| e.0)?;
            Ok(MultiValue::from_vec(vec![LuaValue::UserData(page)]))
        }),
    )
}

fn server_only(lua: &Lua, method: &str) -> ApiResult<()> {
    if with_world(lua, |w| w.is_client) {
        Err(ScriptError(format!(
            "Players:{method}() can only be called by the backend server"
        )))
    } else {
        Ok(())
    }
}

/// `Players:GetProfileConfigurationFromUserIdAsync(userId)`: a dictionary
/// with `BackgroundAssetId` / `FrameAssetId` when present. Locally it is
/// empty; with a users endpoint it asks
/// `GET /v1/users/{id}/profile-configuration`.
pub(super) fn profile_configuration(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user = a.number(0)? as i64;
    server_only(lua, "GetProfileConfigurationFromUserIdAsync")?;
    let Some(url) = web::url(
        lua,
        "users",
        &format!("/v1/users/{user}/profile-configuration"),
    ) else {
        return Outcome::ret(lua, lua.create_table()?);
    };
    web::call(
        lua,
        WebRequest::get(url),
        Box::new(move |lua, answer| {
            let json = web::json(answer)?;
            let t = lua.create_table().map_err(|e| e.to_string())?;
            if let Some(v) = json["backgroundAssetId"].as_i64() {
                t.set("BackgroundAssetId", v as f64)
                    .map_err(|e| e.to_string())?;
            }
            if let Some(v) = json["frameAssetId"].as_i64() {
                t.set("FrameAssetId", v as f64).map_err(|e| e.to_string())?;
            }
            Ok(MultiValue::from_vec(vec![LuaValue::Table(t)]))
        }),
    )
}

fn config_table(a: &Args) -> ApiResult<Table> {
    match a.get(0) {
        LuaValue::Table(t) => Ok(t.clone()),
        LuaValue::Nil => Err(a.missing(0)),
        v => Err(cast_error(v, "Dictionary")),
    }
}

fn user_ids(config: &Table) -> ApiResult<()> {
    let value = config.raw_get::<LuaValue>("UserIds")?;
    let LuaValue::Table(list) = value else {
        return Err(ScriptError(
            "Config must contain field UserIds with type array".into(),
        ));
    };
    let ids: Vec<f64> = list
        .sequence_values::<LuaValue>()
        .filter_map(|v| match v.ok()? {
            LuaValue::Integer(i) => Some(i as f64),
            LuaValue::Number(n) => Some(n),
            _ => None,
        })
        .collect();
    if ids.is_empty()
        || ids.len() > 50
        || ids
            .iter()
            .any(|&n| !n.is_finite() || n.fract() != 0.0 || n <= 0.0)
    {
        return Err(ScriptError(
            "UserIds must be an array of 1 to 50 positive user ids".into(),
        ));
    }
    Ok(())
}

fn optional_bool(config: &Table, field: &str, default: bool) -> ApiResult<bool> {
    match config.raw_get::<LuaValue>(field)? {
        LuaValue::Nil => Ok(default),
        LuaValue::Boolean(b) => Ok(b),
        _ => Err(ScriptError(format!("{field} must be a boolean"))),
    }
}

fn required_string(config: &Table, field: &str, max: usize) -> ApiResult<()> {
    match config.raw_get::<LuaValue>(field)? {
        LuaValue::String(s) if s.to_string_lossy().chars().count() <= max => Ok(()),
        _ => Err(ScriptError(format!(
            "{field} must be a string of at most {max} characters"
        ))),
    }
}

fn validate_ban(config: &Table) -> ApiResult<()> {
    user_ids(config)?;
    let duration = match config.raw_get::<LuaValue>("Duration")? {
        LuaValue::Integer(i) => i as f64,
        LuaValue::Number(n) => n,
        _ => f64::NAN,
    };
    if !duration.is_finite() || duration.fract() != 0.0 || (duration != -1.0 && duration < 1.0) {
        return Err(ScriptError(
            "Duration must be -1 or a positive integer".into(),
        ));
    }
    required_string(config, "DisplayReason", 400)?;
    required_string(config, "PrivateReason", 1000)?;
    let _ = optional_bool(config, "ApplyToUniverse", true)?;
    let _ = optional_bool(config, "ExcludeAltAccounts", false)?;
    let _ = optional_bool(config, "ApplyDeviceBlock", false)?;
    Ok(())
}

fn validate_unban(config: &Table) -> ApiResult<()> {
    let listed = matches!(config.raw_get::<LuaValue>("UserIds")?, LuaValue::Table(_));
    let universe = matches!(
        config.raw_get::<LuaValue>("ApplyToUniverse")?,
        LuaValue::Boolean(_)
    );
    if listed && !universe {
        return Err(ScriptError(
            "Config must contain field ApplyToUniverse with type boolean".into(),
        ));
    }
    user_ids(config)
}

fn banning_enabled(lua: &Lua) -> bool {
    with_world(lua, |w| {
        w.dom
            .find_service("Players")
            .and_then(|p| w.dom.bool_property(p, "BanningEnabled"))
            .unwrap_or(false)
    })
}

/// `Players:BanAsync(config)`: server-only, validates the documented
/// config, requires `BanningEnabled`, then fails offline because banning
/// lives in Roblox's backend. No ban is faked.
pub(super) fn ban(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    server_only(lua, "BanAsync")?;
    let config = config_table(a)?;
    validate_ban(&config)?;
    if !banning_enabled(lua) {
        return Err(ScriptError(
            "Banning is not enabled for this experience".into(),
        ));
    }
    Err(ScriptError("HttpError: ConnectFail".into()))
}

pub(super) fn unban(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    server_only(lua, "UnbanAsync")?;
    let config = config_table(a)?;
    validate_unban(&config)?;
    if !banning_enabled(lua) {
        return Err(ScriptError(
            "Banning is not enabled for this experience".into(),
        ));
    }
    Err(ScriptError("HttpError: ConnectFail".into()))
}

/// `Players:GetBanHistoryAsync(userId)`: server-only, requires
/// `BanningEnabled`, then fails offline without a backend.
pub(super) fn ban_history(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    server_only(lua, "GetBanHistoryAsync")?;
    if !banning_enabled(lua) {
        return Err(ScriptError(
            "Banning is not enabled for this experience".into(),
        ));
    }
    Err(ScriptError("HttpError: ConnectFail".into()))
}

pub(super) fn is_verified(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !a.get(0).is_nil() {
        a.enum_value(lua, 0, "VerifiedLevel")?;
    }
    if with_world(lua, |w| w.is_client) {
        return Err(ScriptError(
            "isVerified() can only be called by the backend server".into(),
        ));
    }
    Outcome::ret(lua, false)
}
