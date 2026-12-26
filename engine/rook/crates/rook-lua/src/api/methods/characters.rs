mod accessories;
mod accessory_list;
mod accessory_rules;
mod appearance;
mod avatar_rules;
mod body;
mod clothing_rules;
mod default_scripts;
mod description_parts;
mod dressing;
mod emotes;
mod focus;
mod friends;
pub(crate) mod ik;
mod legacy_data;
pub(crate) mod movement;
pub(crate) mod ownership;
mod player_camera;
mod player_rules;
mod player_view;
mod players_api;
pub(crate) mod rig_descriptions;
mod rigs;
mod rule_settings;
pub(crate) mod seats;
mod skateboard;
pub(crate) mod spawning;
mod statuses;
mod stream;
mod teams;
mod wearing;
pub(crate) mod worn;
pub(crate) mod wrap;

use mlua::{Lua, Value as LuaValue};
use rook_dom::{DomError, InstanceId};
use rook_types::Value;

use crate::api::instance::push_instance;
use crate::api::methods::{RawMethod, mutate, ret_instance, ret_instances};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::World;
use crate::types::enums::enum_item;

pub(crate) use accessories::{head_weld, weld_loose as weld_loose_accessories};
pub(crate) use appearance::request as request_avatar;
pub use appearance::{Avatar, Scales};
pub(crate) use appearance::{after_scale_write, before_scale_write, paint_body_colors};
pub use default_scripts::{BuildDefaultScript, DefaultScript, DefaultScripts};
pub use dressing::Dressed;
pub(crate) use dressing::Looks;
pub(crate) use dressing::arrived as look_arrived;
pub(crate) use dressing::replicated as look_replicated;
pub(crate) use focus::Focuses;
pub use rigs::{BuildRig, RigSource, RigType};
pub(crate) use stream::StreamRequests;
pub(crate) use worn::Slot;

/// The names a character's root part goes by, in the order they're looked
/// for.
const ROOT_NAMES: [&str; 3] = ["HumanoidRootPart", "Torso", "UpperTorso"];

/// A character's root part, the one answer to "where is this character"
/// (movement, `Humanoid.RootPart`, ClickDetector reach, the client's pose
/// sync, lassos): its model's HumanoidRootPart, else a legacy body's
/// Torso, else an R15 body's UpperTorso (Observed for `RootPart`; a lasso
/// measured starting at the HumanoidRootPart, not the Torso beside it).
pub fn root_part(dom: &rook_dom::Dom, model: InstanceId) -> Option<InstanceId> {
    ROOT_NAMES
        .into_iter()
        .filter_map(|name| dom.find_first_child(model, name, false))
        .find(|&p| dom.is_a(p, "BasePart"))
}

pub fn character_root(dom: &rook_dom::Dom, player: InstanceId) -> Option<InstanceId> {
    root_part(dom, dom.ref_property(player, "Character")?)
}

fn is_own_character(w: &World, model: InstanceId) -> bool {
    w.is_client
        && (w.dom.local_player()).and_then(|p| w.dom.ref_property(p, "Character")) == Some(model)
}

pub fn humanoid_root(dom: &rook_dom::Dom, humanoid: InstanceId) -> Option<InstanceId> {
    root_part(dom, dom.parent(humanoid)?)
}

/// The Humanoid whose root part `part` is. Cheap for any other part: it
/// looks no further than the part's name.
pub fn humanoid_of_root(dom: &rook_dom::Dom, part: InstanceId) -> Option<InstanceId> {
    if !ROOT_NAMES.contains(&dom.name(part)) {
        return None;
    }
    let model = dom.parent(part)?;
    let humanoid = dom.find_first_child_of_class(model, "Humanoid")?;
    (root_part(dom, model) == Some(part)).then_some(humanoid)
}

pub(crate) fn only_checks_arguments(owner: &str, name: &str) -> bool {
    let name = name.strip_suffix("Async").unwrap_or(name);
    match owner {
        "AvatarEditorService" => matches!(
            name,
            "GetBatchItemDetails"
                | "GetItemDetails"
                | "GetBundlesByAssetId"
                | "GetFavorite"
                | "GetOutfitDetails"
                | "GetInventory"
                | "GetRecommendedAssets"
                | "GetRecommendedBundles"
                | "SearchCatalog"
                | "PromptCreateOutfit"
                | "PromptDeleteOutfit"
                | "PromptRenameOutfit"
                | "PromptSaveAvatar"
                | "PromptSetFavorite"
                | "PromptUpdateOutfit"
        ),
        _ => false,
    }
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if only_checks_arguments(owner, name) {
        return Some(players_api::unavailable);
    }
    if owner == "AvatarEditorService" && matches!(name, "GetOutfits" | "GetOutfitsAsync") {
        return Some(players_api::outfits);
    }
    if owner == "Player"
        && let Some(m) = legacy_data::native(name).or_else(|| friends::native(name))
    {
        return Some(m);
    }
    if let Some(m) = ik::native(owner, name) {
        return Some(m);
    }
    if let Some(m) = wrap::native(owner, name) {
        return Some(m);
    }
    if owner == "Humanoid"
        && let Some(m) = movement::native(name).or_else(|| statuses::native(name))
    {
        return Some(m);
    }
    Some(match (owner, name) {
        ("Players", "GetPlayers" | "getPlayers" | "players") => get_players,
        ("Players", "GetPlayerFromCharacter" | "playerFromCharacter") => player_from_character,
        ("Players", "GetPlayerByUserId") => player_by_user_id,
        (
            "Players",
            "CreateHumanoidModelFromDescription" | "CreateHumanoidModelFromDescriptionAsync",
        ) => players_api::create_from_description,
        ("Players", "CreateHumanoidModelFromUserId" | "CreateHumanoidModelFromUserIdAsync") => {
            players_api::create_from_user_id
        }
        (
            "Players",
            "GetHumanoidDescriptionFromOutfitId" | "GetHumanoidDescriptionFromOutfitIdAsync",
        ) => players_api::description_from_outfit_id,
        ("Players", "GetCharacterAppearanceAsync") => players_api::character_appearance,
        ("Players", "GetFriendsAsync") => players_api::friends,
        ("Players", "GetProfileConfigurationFromUserIdAsync") => players_api::profile_configuration,
        ("Players", "BanAsync") => players_api::ban,
        ("Players", "UnbanAsync") => players_api::unban,
        ("Players", "GetBanHistoryAsync") => players_api::ban_history,
        ("Player", "LoadCharacter" | "LoadCharacterAsync") => load_character,
        (
            "Player",
            "LoadCharacterWithHumanoidDescriptionAsync" | "LoadCharacterWithHumanoidDescription",
        ) => load_character_with_humanoid_description,
        ("Player", "GetCameraState") => player_camera::get_camera_state,
        ("Player", "LoadCharacterWithAvatarRulesAsync") => {
            player_rules::load_character_with_avatar_rules
        }
        ("Player", "IsVerified") => players_api::is_verified,
        ("Player", "ClearCharacterAppearance") => appearance::clear_character_appearance,
        ("Player", "ClearCachedAvatarAppearance") => appearance::clear_cached_avatar_appearance,
        ("Humanoid", "TakeDamage") => take_damage,
        ("Player", "LoadCharacterAppearance") => appearance::load_character_appearance,
        ("Humanoid", "ApplyAvatarRulesAsync") => avatar_rules::apply,
        ("Humanoid", "GetCanCollideOnDeath") => avatar_rules::can_collide_on_death,
        ("Humanoid", "GetLimb") => body::limb,
        ("Humanoid", "GetBodyPartR15") => body::body_part,
        ("Humanoid", "ReplaceBodyPartR15") => body::replace,
        ("Humanoid", "BuildRigFromAttachments") => body::build_rig,
        ("Humanoid", "PlayEmote" | "PlayEmoteAsync") => emotes::play,
        (
            "Players",
            "GetHumanoidDescriptionFromUserId" | "GetHumanoidDescriptionFromUserIdAsync",
        ) => appearance::description_from_user_id,
        ("Players", "GetCharacterAppearanceInfoAsync") => appearance::character_appearance_info,
        ("Player", "HasAppearanceLoaded") => appearance::has_appearance_loaded,
        ("Humanoid", "ApplyDescription" | "ApplyDescriptionAsync") => appearance::apply_description,
        ("Humanoid", "ApplyDescriptionReset" | "ApplyDescriptionResetAsync") => {
            appearance::apply_description_reset
        }
        ("Humanoid", "GetAppliedDescription") => appearance::get_applied_description,
        ("Humanoid", "AddAccessory") => accessories::add_accessory,
        ("Humanoid", "GetAccessories") => accessories::get_accessories,
        ("Humanoid", "RemoveAccessories") => accessories::remove_accessories,
        ("AccessoryDescription" | "MakeupDescription", "GetAppliedInstance") => {
            description_parts::get_applied_instance
        }
        ("HumanoidRigDescription", "GetJoint") => rig_descriptions::humanoid_get_joint,
        ("HumanoidRigDescription", "GetJointFromName") => {
            rig_descriptions::humanoid_joint_from_name
        }
        ("HumanoidRigDescription", "GetJointNames") => rig_descriptions::humanoid_joint_names,
        ("HumanoidRigDescription", "GetR15JointLabels") => {
            rig_descriptions::humanoid_r15_joint_labels
        }
        ("HumanoidRigDescription", "GetR15JointNames") => {
            rig_descriptions::humanoid_r15_joint_names
        }
        ("HumanoidRigDescription", "GetR6JointNames") => rig_descriptions::humanoid_r6_joint_names,
        ("HumanoidRigDescription" | "DigitsRigDescription", "SetJoint") => {
            rig_descriptions::set_joint
        }
        ("HumanoidRigDescription", "SetTposeAdjustment") => {
            rig_descriptions::humanoid_set_tpose_adjustment
        }
        ("DigitsRigDescription", "GetFingerControl") => rig_descriptions::digits_get_finger_control,
        ("DigitsRigDescription", "GetFingerTip") => rig_descriptions::digits_get_finger_tip,
        ("DigitsRigDescription", "SetFingerControl") => rig_descriptions::digits_set_finger_control,
        ("DigitsRigDescription", "SetFingerTip") => rig_descriptions::digits_set_finger_tip,
        ("HumanoidDescription", "GetAccessories") => accessory_list::get_accessories,
        ("HumanoidDescription", "SetAccessories") => accessory_list::set_accessories,
        ("HumanoidDescription", "GetEmotes") => emotes::get_emotes,
        ("HumanoidDescription", "SetEmotes") => emotes::set_emotes,
        ("HumanoidDescription", "AddEmote") => emotes::add_emote,
        ("HumanoidDescription", "RemoveEmote") => emotes::remove_emote,
        ("HumanoidDescription", "GetEquippedEmotes") => emotes::get_equipped_emotes,
        ("HumanoidDescription", "SetEquippedEmotes") => emotes::set_equipped_emotes,
        ("BasePart", "GetNetworkOwner") => ownership::get_network_owner,
        ("BasePart", "GetNetworkOwnershipAuto") => ownership::get_network_ownership_auto,
        ("BasePart", "SetNetworkOwner") => ownership::set_network_owner,
        ("BasePart", "SetNetworkOwnershipAuto") => ownership::set_network_ownership_auto,
        ("BasePart", "CanSetNetworkOwnership") => ownership::can_set_network_ownership,
        ("StarterPlayer", "GetLoadCharacterLayeredClothing") => layered_clothing,
        ("StarterPlayer", "SetLoadCharacterLayeredClothing") => set_layered_clothing,
        ("PlayerViewService", "GetDeviceCameraCFrame") => player_view::get_device_camera_cframe,
        ("SkateboardPlatform", "ApplySpecificImpulse") => skateboard::apply_specific_impulse,
        ("Teams", "RebalanceTeams") => teams::rebalance,
        ("Team", "GetPlayers") => team_players,
        ("Seat" | "VehicleSeat", "Sit") => seats::sit,
        ("Player", "Move") => movement::move_player,
        ("Player", "DistanceFromCharacter") => distance_from_character,
        ("Player", "GetJoinData") => get_join_data,
        ("Player", "Kick") => kick_player,
        ("Player", "AddReplicationFocus") => focus::add_replication_focus,
        ("Player", "RemoveReplicationFocus") => focus::remove_replication_focus,
        ("Player", "RequestStreamAroundAsync") => stream::request_stream_around_async,
        _ => return None,
    })
}

fn layered_clothing(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let value = with_world(lua, |w| {
        w.dom.enum_property(this, "LoadCharacterLayeredClothing")
    });
    Outcome::ret(
        lua,
        enum_item(
            lua,
            "LoadCharacterLayeredClothing",
            value.unwrap_or_default(),
        )?,
    )
}

fn set_layered_clothing(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let value = a.enum_value(lua, 0, "LoadCharacterLayeredClothing")?;
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, "LoadCharacterLayeredClothing", Value::Enum(value))
    })?;
    Outcome::ret(lua, ())
}

pub(super) fn players_of(w: &World, this: InstanceId) -> Vec<InstanceId> {
    w.dom
        .children(this)
        .iter()
        .copied()
        .filter(|c| w.dom.is_a(*c, "Player"))
        .collect()
}

pub(super) fn get_players(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    ret_instances(lua, &with_world(lua, |w| players_of(w, this)))
}

/// `Team:GetPlayers()`: the players on it, which only a team in Teams has
/// (measured: the error, for one out of Teams).
fn team_players(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let players = with_world(lua, |w| {
        let dom = &w.dom;
        let in_teams = dom
            .parent(this)
            .is_some_and(|p| dom.class_name(p) == "Teams");
        let all = dom.find_service("Players").map(|p| players_of(w, p));
        in_teams.then(|| {
            (all.unwrap_or_default().into_iter())
                .filter(|&p| dom.ref_property(p, "Team") == Some(this))
                .collect::<Vec<_>>()
        })
    })
    .ok_or_else(|| {
        ScriptError(
            "Team:GetPlayers() failed because team must be a child of the Teams service".into(),
        )
    })?;
    ret_instances(lua, &players)
}

pub(super) fn player_from_character(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let character = a.opt_instance(0)?;
    let found = character.and_then(|c| {
        with_world(lua, |w| {
            players_of(w, this)
                .into_iter()
                .find(|p| w.dom.ref_property(*p, "Character") == Some(c))
        })
    });
    ret_instance(lua, found)
}

pub(super) fn player_by_user_id(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user_id = a.number(0)? as i64;
    let found = with_world(lua, |w| {
        players_of(w, this)
            .into_iter()
            .find(|p| w.dom.number_property(*p, "UserId") == Some(user_id as f64))
    });
    ret_instance(lua, found)
}

/// The distance from the character's Head to a point, 0 without a
/// character (creator-docs Player:DistanceFromCharacter). A character
/// without a Head part also reads 0 (Inference).
fn distance_from_character(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let point = match a.get(0) {
        LuaValue::Vector(_) => a.vector3(0)?.0,
        _ => return Err(a.cast_error(0, "Vector3")),
    };
    let head = with_world(lua, |w| {
        let dom = &w.dom;
        let character = dom.ref_property(this, "Character")?;
        let head = dom.find_first_child(character, "Head", false)?;
        dom.is_a(head, "BasePart")
            .then(|| dom.cframe_property(head, "CFrame"))
            .flatten()
    });
    let distance = head.map_or(0.0, |cf| cf.position.distance(point));
    Outcome::ret(lua, distance)
}

fn get_join_data(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let stored = with_world(lua, |w| w.join_data.get(&this).cloned());
    let data = match stored {
        Some(data) => crate::api::methods::teleport::copy_value(lua, &LuaValue::Table(data))?,
        None => LuaValue::Table(lua.create_table().map_err(|e| ScriptError(e.to_string()))?),
    };
    Outcome::ret(lua, data)
}

/// Health goes down unless the character has a ForceField (creator-docs
/// Humanoid:TakeDamage). Death handling arrives with characters.
pub(super) fn take_damage(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let amount = a.number(0)?;
    mutate(lua, |w| {
        let protected = w.dom.parent(this).is_some_and(|p| {
            w.dom
                .children(p)
                .iter()
                .any(|c| w.dom.is_a(*c, "ForceField"))
        });
        if protected {
            return Ok(());
        }
        // `Health` is a view of the stored `Health_XML`.
        let health = w.dom.number_property(this, "Health_XML").unwrap_or(0.0);
        let pid = w
            .dom
            .property_id(this, "Health_XML")
            .ok_or(DomError::Stale)?;
        let left = health - amount;
        let left = if w.movement.has_lived(this) {
            left.max(0.0)
        } else {
            left
        };
        w.dom.set_property(this, pid, Value::Float32(left as f32))
    })?;
    Outcome::ret(lua, ())
}

/// `Player:Kick(message)`: disconnects the player and fires
/// `Players.PlayerRemoving(player, Enum.PlayerExitReason.CreatorKick)` when
/// the session host carries it out on the next server frame. The server may
/// kick any connected player; a client script may only kick its own local
/// player (creator-docs Player:Kick). A missing message asks for the default
/// notice; the host hides custom messages over 500 bytes.
fn kick_player(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let message = a.opt_string(0)?;
    with_world(lua, |w| -> Result<(), ScriptError> {
        if w.dom.is_destroyed(this) || w.dom.parent(this).is_none() {
            return Ok(());
        }
        if w.is_client {
            if w.dom.local_player() != Some(this) {
                return Err(ScriptError(
                    "Kick can only be called on the local player from the client".into(),
                ));
            }
        } else if !w.client_players.contains(&this) {
            return Err(ScriptError(
                "Player:Kick() can only be called on a connected player".into(),
            ));
        }
        if !w.kick_requests.iter().any(|r| r.player == this) {
            w.kick_requests.push(crate::KickRequest {
                player: this,
                message,
            });
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

/// `Player:LoadCharacter()`: the server spawns the player a new character.
pub(super) fn load_character(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if with_world(lua, |w| w.is_client) {
        return Err(ScriptError(
            "LoadCharacter can only be called by the backend server".into(),
        ));
    }
    if let Some(outcome) = appearance::fetch_for_load(lua, this, None)? {
        return Ok(outcome);
    }
    spawn_character(lua, this)?;
    Outcome::ret(lua, ())
}

fn load_character_with_humanoid_description(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let description = a.instance(0)?;
    if !with_world(lua, |w| w.dom.is_a(description, "HumanoidDescription")) {
        return Err(ScriptError(
            "Argument 1 is invalid: expected 'HumanoidDescription' instance type".into(),
        ));
    }
    if !a.get(1).is_nil() {
        let _ = a.enum_value(lua, 1, "AssetTypeVerification")?;
    }
    if with_world(lua, |w| w.is_client) {
        return Err(ScriptError(
            "LoadCharacter can only be called by the backend server".into(),
        ));
    }
    let avatar = with_world(lua, |w| {
        let mut avatar = appearance::read_description(&w.dom, description);
        if let Some(cached) = w.avatars.get(&this) {
            avatar.rig = cached.rig;
        }
        appearance::warn_duplicate_description_assets(w, description);
        avatar
    });
    let (_, done) = spawn_character_with(
        lua,
        this,
        Some(&(description, avatar)),
        None,
        Some(lua.current_thread()),
    )?;
    if done {
        Outcome::ret(lua, ())
    } else {
        Ok(Outcome::Yield)
    }
}

/// Spawn `player` a new character, in creator-docs order (Player:
/// LoadCharacter, CharacterAdded, StarterGui, StarterPack): the old
/// character is removed; the new one is built (`rigs::body`) with
/// StarterCharacterScripts' contents and placed on a spawn; the Backpack
/// and PlayerGui are refilled; `Player.Character` is set and
/// CharacterAdded fires, and only then is the character parented to
/// Workspace.
pub(crate) fn spawn_character(lua: &Lua, player: InstanceId) -> ApiResult<InstanceId> {
    let (character, _) = spawn_character_with(lua, player, None, None, None)?;
    Ok(character)
}

fn spawn_character_with(
    lua: &Lua,
    player: InstanceId,
    look_ref: Option<&(InstanceId, Avatar)>,
    rules: Option<player_rules::SpawnRules>,
    thread: Option<mlua::Thread>,
) -> ApiResult<(InstanceId, bool)> {
    if let Some(previous) = with_world(lua, |w| w.looks.retired.remove(&player)) {
        mutate(lua, |w| {
            if w.dom.is_destroyed(previous) {
                return Ok(());
            }
            w.dom.destroy(previous)
        })?;
    }
    let old = with_world(lua, |w| w.dom.ref_property(player, "Character"));
    if let Some(old) = old {
        let ud = push_instance(lua, old)?;
        fire(
            lua,
            &SignalKey::event(player, "CharacterRemoving"),
            &[LuaValue::UserData(ud)],
        );
        mutate(lua, |w| {
            if w.dom.is_destroyed(old) {
                return Ok(());
            }
            w.dom.set_parent(old, None)
        })?;
    }
    let (character, head_to_quiet) = mutate(lua, |w| {
        let first = w.spawned.insert(player);
        if !first {
            w.reloaded.insert(player);
        }
        let rigs::Body {
            model: character,
            head_to_quiet,
        } = match look_ref {
            Some((_, avatar)) => rigs::body_with(w, player, avatar)?,
            None => match rules {
                Some(rules) => rigs::body_with_rule(w, player, rules.rig)?,
                None => rigs::body(w, player)?,
            },
        };
        if let Some((description, avatar)) = look_ref {
            appearance::apply_spawn_description(w, character, *description, avatar)?;
        }
        if let Some(rules) = &rules
            && let Some(humanoid) = w.dom.find_first_child_of_class(character, "Humanoid")
        {
            let root = if w.dom.enum_item_property(humanoid, "RigType") == Some("R15") {
                root_part(&w.dom, character)
            } else {
                None
            };
            avatar_rules::apply_to(w, character, humanoid, root, &rules.collision)?;
        }
        movement::apply_starter_settings(&mut w.dom, character)?;
        let (at, spawn) = spawning::spawn_point(w, player, character);
        let dom = &mut w.dom;
        if let Some(root) = root_part(dom, character) {
            rigs::place_at(dom, character, root, at)?;
        }
        // Measured: the character's Humanoid shows the player's DisplayName.
        if let (Some(humanoid), Some(name)) = (
            dom.find_first_child_of_class(character, "Humanoid"),
            dom.string_property(player, "DisplayName"),
        ) {
            dom.set_property_by_name(humanoid, "DisplayName", Value::String(name))?;
        }
        if let Some(scripts) = dom
            .find_service("StarterPlayer")
            .and_then(|sp| dom.find_first_child(sp, "StarterCharacterScripts", false))
        {
            copy_children(dom, scripts, character)?;
        }
        default_scripts::install(w, character)?;
        if let Some(humanoid) = w.dom.find_first_child_of_class(character, "Humanoid")
            && w.dom
                .find_first_child_of_class(humanoid, "Animator")
                .is_none()
        {
            let animator = w.dom.create_by_name("Animator")?;
            w.dom.set_parent(animator, Some(humanoid))?;
        }
        spawning::protect(w, character, spawn)?;
        let dom = &mut w.dom;
        refill_backpack(dom, player, first)?;
        reset_player_gui(dom, player, first)?;
        Ok((character, head_to_quiet))
    })?;
    let assigned = with_world(lua, |w| -> Result<_, DomError> {
        let start = w.dom.journal().end();
        w.dom
            .set_property_by_name(player, "Character", Value::Ref(Some(character.to_ref())))?;
        Ok(start..w.dom.journal().end())
    })
    .map_err(ScriptError::from)?;
    let ud = push_instance(lua, character)?;
    fire(
        lua,
        &SignalKey::event(player, "CharacterAdded"),
        &[LuaValue::UserData(ud)],
    );
    crate::runtime::threads::dispatch_range(lua, assigned);
    with_world(lua, |w| {
        match head_to_quiet.filter(|&head| !w.dom.is_destroyed(head)) {
            Some(head) => (w.dom).set_property_by_name(head, "CanCollide", Value::Bool(false)),
            None => Ok(()),
        }
    })
    .map_err(ScriptError::from)?;
    let done = match look_ref {
        Some((_, avatar)) => appearance::wear_description(lua, player, character, avatar, thread),
        None => {
            appearance::wear(lua, player, character, rules.as_ref());
            true
        }
    };
    mutate(lua, |w| {
        let workspace = w.dom.find_service("Workspace").ok_or(DomError::Stale)?;
        w.dom.set_parent(character, Some(workspace))
    })?;
    if let Some(old) = old {
        with_world(lua, |w| w.looks.retired.insert(player, old));
    }
    Ok((character, done))
}

/// Copies of `from`'s archivable children under `to`.
fn copy_children(
    dom: &mut rook_dom::Dom,
    from: InstanceId,
    to: InstanceId,
) -> Result<(), DomError> {
    for child in dom.children(from).to_vec() {
        if let Some(copy) = dom.clone_instance(child) {
            dom.set_parent(copy, Some(to))?;
        }
    }
    Ok(())
}

/// The Backpack holds a fresh copy of StarterPack.
fn refill_backpack(
    dom: &mut rook_dom::Dom,
    player: InstanceId,
    first: bool,
) -> Result<(), DomError> {
    let Some(mut backpack) = dom.find_first_child(player, "Backpack", false) else {
        return Ok(());
    };
    if first {
        for old in dom.children(backpack).to_vec() {
            dom.destroy(old)?;
        }
    } else {
        dom.destroy(backpack)?;
        backpack = dom.create_by_name("Backpack")?;
        dom.set_parent(backpack, Some(player))?;
    }
    if let Some(pack) = dom.find_service("StarterPack") {
        copy_children(dom, pack, backpack)?;
    }
    match dom.find_first_child(player, "StarterGear", false) {
        Some(gear) => copy_children(dom, gear, backpack),
        None => Ok(()),
    }
}

/// GUIs with `ResetOnSpawn` are replaced by fresh copies from StarterGui;
/// ones without it stay, and aren't copied again (Inference: matched by
/// name). The `first` spawn keeps every GUI the server gave before it
/// (Confirmed in Studio: a ScreenGui parented in PlayerAdded outlives the
/// first character, but not a LoadCharacter after it, even with
/// `Character` nil).
fn reset_player_gui(
    dom: &mut rook_dom::Dom,
    player: InstanceId,
    first: bool,
) -> Result<(), DomError> {
    let Some(gui) = dom.find_first_child(player, "PlayerGui", false) else {
        return Ok(());
    };
    let keeps = |dom: &rook_dom::Dom, id| dom.bool_property(id, "ResetOnSpawn") == Some(false);
    let mut kept = Vec::new();
    for old in dom.children(gui).to_vec() {
        if keeps(dom, old) {
            kept.push(dom.name(old).to_owned());
        } else if !first {
            dom.destroy(old)?;
        }
    }
    let Some(starter) = dom.find_service("StarterGui") else {
        return Ok(());
    };
    for child in dom.children(starter).to_vec() {
        if keeps(dom, child) && kept.iter().any(|k| k == dom.name(child)) {
            continue;
        }
        if let Some(copy) = dom.clone_instance(child) {
            dom.set_parent(copy, Some(gui))?;
        }
    }
    Ok(())
}
