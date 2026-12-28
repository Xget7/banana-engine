//! Loading tracks: `LoadAnimation` on an Animator, or on the Humanoid or
//! AnimationController that holds one, and the tracks playing on each.

use crate::characters_area::AT;
use mlua::{Function, Lua, MultiValue, Table, Value as LuaValue};
use rook_dom::InstanceId;

use crate::animation::{self, track::Track};
use crate::api::instance::push_instance;
use crate::api::methods::web::pages;
use crate::api::methods::{RawMethod, mutate, ret_instance, ret_instances};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::args::is_bare_userdata;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Animator", "LoadAnimation") => load_animation,
        ("Humanoid", "LoadAnimation" | "loadAnimation")
        | ("AnimationController", "LoadAnimation") => |lua, this, a| {
            animation_argument(lua, a)?;
            let animator = holder_animator(lua, this)?;
            load_animation(lua, animator, a)
        },
        ("Animator", "GetPlayingAnimationTracks") => playing_tracks,
        ("Animator", "GetPlayingAnimationTracksCoreScript") => playing_tracks_core,
        ("Humanoid" | "AnimationController", "GetPlayingAnimationTracks") => {
            |lua, this, a| match animator_of(lua, this, false)? {
                Some(animator) => playing_tracks(lua, animator, a),
                None => ret_instances(lua, &[]),
            }
        }
        ("KeyframeSequenceProvider", "RegisterKeyframeSequence") => |lua, _, a| {
            if is_bare_userdata(a.get(0)) {
                return Outcome::ret(lua, "8e136ca3d52a9fe1f9aae9ad345b1595");
            }
            register_content(lua, a, "Instance")
        },
        ("KeyframeSequenceProvider", "RegisterActiveKeyframeSequence") => {
            |lua, _, a| refuse_active(lua, a, "Instance")
        }
        ("KeyframeSequenceProvider", "GetKeyframeSequenceAsync") => get_keyframe_sequence_async,
        ("AnimationClipProvider", "RegisterAnimationClip") => {
            |lua, _, a| register_content(lua, a, "AnimationClip")
        }
        ("AnimationClipProvider", "RegisterActiveAnimationClip") => {
            |lua, _, a| refuse_active(lua, a, "AnimationClip")
        }
        ("AnimationClipProvider", "GetAnimationClipAsync") => get_animation_clip_async,
        ("AnimationClipProvider", "GetClipEvaluatorAsync") => get_clip_evaluator_async,
        ("AnimationClipProvider", "GetAnimations" | "GetAnimationsAsync") => {
            get_animation_clip_animations
        }
        ("KeyframeSequenceProvider", "GetAnimations" | "GetAnimationsAsync") => get_animations,
        _ => return None,
    })
}

/// The Animator under a Humanoid or AnimationController; `make` puts one
/// there when it has none, as their `LoadAnimation` does (Confirmed:
/// creator-docs Animator, "Humanoid:LoadAnimation() and
/// AnimationController:LoadAnimation() will create an Animator if one does
/// not already exist").
fn animator_of(lua: &Lua, holder: InstanceId, make: bool) -> ApiResult<Option<InstanceId>> {
    let found = with_world(lua, |w| w.dom.find_first_child_of_class(holder, "Animator"));
    if found.is_some() || !make {
        return Ok(found);
    }
    let animator = mutate(lua, |w| {
        let animator = w.dom.create_by_name("Animator")?;
        w.dom.set_parent(animator, Some(holder))?;
        Ok(animator)
    })?;
    Ok(Some(animator))
}

/// A Humanoid or AnimationController loads only in the DataModel; an
/// Animator loads anywhere. Inference: the wording
/// developers quote from Roblox, with the receiver's class and full name.
fn in_game(lua: &Lua, this: InstanceId) -> ApiResult<()> {
    let outside = with_world(lua, |w| {
        let root = w.dom.root();
        (!w.dom.ancestors(this).any(|a| a == root))
            .then(|| (w.dom.class_name(this).to_owned(), w.dom.full_name(this)))
    });
    match outside {
        None => Ok(()),
        Some((class, name)) => Err(ScriptError(format!(
            "LoadAnimation requires the {class} object ({name}) to be a descendant of the game object"
        ))),
    }
}

pub(super) fn holder_animator(lua: &Lua, holder: InstanceId) -> ApiResult<InstanceId> {
    in_game(lua, holder)?;
    Ok(animator_of(lua, holder, true)?.expect("made when missing"))
}

fn animation_argument(lua: &Lua, a: &Args) -> ApiResult<InstanceId> {
    a.object_of(lua, 0, "Animation")?
        .ok_or_else(|| ScriptError("LoadAnimation requires an Animation object".into()))
}

/// `LoadAnimation(animation)`: a new AnimationTrack, named as the
/// Animation (Inference), with no parent. Its clip starts loading now.
fn load_animation(lua: &Lua, animator: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let animation = animation_argument(lua, a)?;
    check_asset_id(lua, animator, animation)?;
    let track = load_track(lua, animator, animation)?;
    ret_instance(lua, Some(track))
}

fn check_asset_id(lua: &Lua, animator: InstanceId, animation: InstanceId) -> ApiResult<()> {
    let (url, in_game) = with_world(lua, |w| {
        let root = w.dom.root();
        (
            animation::animation_url(&w.dom, animation).unwrap_or_default(),
            w.dom.ancestors(animator).any(|a| a == root),
        )
    });
    if url.is_empty() {
        Err(ScriptError(
            "LoadAnimation requires the asset id to not be empty".into(),
        ))
    } else if in_game && !url.contains("://") && !animation::is_animation_clip_id(&url) {
        Err(ScriptError(
            "Invalid animation id '<error: unknown AssetId protocol>': ".into(),
        ))
    } else {
        Ok(())
    }
}

pub(super) fn load_track(
    lua: &Lua,
    animator: InstanceId,
    animation: InstanceId,
) -> ApiResult<InstanceId> {
    with_world(lua, |w| -> Result<InstanceId, rook_dom::DomError> {
        let track = w.dom.create_by_name("AnimationTrack")?;
        let name = w.dom.name(animation).to_owned();
        w.dom.set_name(track, name)?;
        let id = animation::animation_id(&w.dom, animation).unwrap_or_default();
        let key = animation::clip_key(&w.dom, animation);
        if let Some(key) = key {
            animation::request(w, key);
            if !w.is_client && matches!(key, animation::ClipKey::Registered(_)) {
                animation::delay_length(w, key);
            }
        }
        let a = &mut w.area[AT].animation;
        a.tracks
            .insert(track, Track::new(animator, animation, id, key));
        a.animators.entry(animator).or_default().push(track);
        Ok(track)
    })
    .map_err(ScriptError::from)
}

/// `GetPlayingAnimationTracks()`: the active tracks, in load order,
/// including ones fading out after `Stop`; a track leaves the list once
/// its weight reaches zero (creator-docs Animator).
pub(super) fn playing_tracks(lua: &Lua, animator: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let tracks = with_world(lua, |w| {
        let a = &w.area[AT].animation;
        (a.tracks_of(&w.dom, animator).into_iter())
            .filter(|t| a.tracks.get(t).is_some_and(|t| t.active))
            .collect::<Vec<_>>()
    });
    ret_instances(lua, &tracks)
}

fn playing_tracks_core(lua: &Lua, animator: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !crate::api::scripts::caller_is_core(lua) {
        return Err(ScriptError(
            "The current thread cannot call 'GetPlayingAnimationTracksCoreScript' (lacking capability RobloxScript)"
                .into(),
        ));
    }
    playing_tracks(lua, animator, a)
}

/// `GetKeyframeSequenceAsync(assetId)`: the KeyframeSequence an animation
/// asset holds, or a fresh copy of a registered one
/// (creator-docs KeyframeSequenceProvider). Every call copies, so changing
/// a returned sequence changes no other.
fn get_keyframe_sequence_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let url = a.string(0)?;
    let trimmed = url.trim();
    if animation::is_temporary_id(trimmed) || animation::is_animation_clip_id(trimmed) {
        let sequence = with_world(lua, |w| animation::retrieve_keyframe_sequence(w, trimmed))
        .ok_or_else(|| {
            ScriptError(format!(
                "KeyframeSequenceProvider:GetKeyframeSequenceAsync() failed: no KeyframeSequence is registered as {url}"
            ))
        })?;
        return ret_instance(lua, Some(sequence));
    }
    let asset = match rook_content::ContentRef::parse(&url) {
        Some(rook_content::ContentRef::Asset { id, .. }) => i64::try_from(id).ok(),
        _ => None,
    };
    let Some(asset) = asset else {
        return Err(ScriptError(format!(
            "KeyframeSequenceProvider:GetKeyframeSequenceAsync() failed: \"{url}\" is not an animation content id"
        )));
    };
    let helper: Function = lua.named_registry_value("rook.get_keyframe_sequence")?;
    Ok(Outcome::Call(
        helper,
        MultiValue::from_vec(vec![LuaValue::Number(asset as f64)]),
    ))
}

/// `GetAnimations(userId)` and `GetAnimationsAsync(userId)`: an
/// InventoryPages of a user's animations (creator-docs
/// KeyframeSequenceProvider). No user owns an animation in Rook's local
/// session, so the page is empty and finished.
fn get_animations(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    user_animations(lua, a, "KeyframeSequenceProvider")
}

fn get_animation_clip_animations(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    user_animations(lua, a, "AnimationClipProvider")
}

fn user_animations(lua: &Lua, a: &Args, provider: &str) -> ApiResult<Outcome> {
    let user = match a.get(0) {
        LuaValue::Nil => return Err(a.missing(0)),
        value => {
            crate::runtime::ctx::args::number_of(value).ok_or_else(|| a.cast_error(0, "User"))?
        }
    };
    if user.is_nan() || user <= 0.0 {
        return Err(ScriptError(format!(
            "{provider}:GetAnimations userId is not a positive number!"
        )));
    }
    let page = pages::create_values(lua, "InventoryPages", Vec::new(), 10)?;
    Outcome::ret(lua, page)
}

/// `RegisterAnimationClip(clip)` and `RegisterKeyframeSequence(sequence)`:
/// an id an Animation can name to play the clip as it is now (creator-docs
/// AnimationClipProvider).
fn register_content(lua: &Lua, a: &Args, class: &str) -> ApiResult<Outcome> {
    let Some(clip) = a.object_of(lua, 0, class)? else {
        return Err(ScriptError("Unable to cast value to Object".into()));
    };
    let (id, stored) = with_world(lua, |w| {
        let (id, stored) = animation::register_animation_clip(w, clip);
        animation::clips::registered_here(w, &id);
        (id, stored)
    });
    hold_animation_clip(lua, &id, stored)?;
    Outcome::ret(lua, id)
}

pub(super) fn hold_animation_clip(lua: &Lua, id: &str, clip: InstanceId) -> ApiResult<()> {
    let held: Table = match lua.named_registry_value::<Option<Table>>("rook.animation_clips")? {
        Some(held) => held,
        None => {
            let held = lua.create_table()?;
            lua.set_named_registry_value("rook.animation_clips", held.clone())?;
            held
        }
    };
    held.set(id, push_instance(lua, clip)?)?;
    Ok(())
}

pub(super) fn drop_animation_clips(lua: &Lua, ids: &[String]) -> ApiResult<()> {
    if let Some(held) = lua.named_registry_value::<Option<Table>>("rook.animation_clips")? {
        for id in ids {
            held.set(id.as_str(), mlua::Value::Nil)?;
        }
    }
    Ok(())
}

fn refuse_active(lua: &Lua, a: &Args, class: &str) -> ApiResult<Outcome> {
    if a.object(0)?.is_some() && a.object_of(lua, 0, class)?.is_none() {
        return Err(ScriptError("Unable to cast value to Object".into()));
    }
    Err(ScriptError(
        "Usage error: RegisterActiveKeyframeSequence can only be used in Solo mode.".into(),
    ))
}

/// `GetAnimationClipAsync(assetId)`: the shared AnimationClip a registered
/// content id names, or the AnimationClip an animation asset holds
/// (creator-docs AnimationClipProvider).
fn get_animation_clip_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let url = a.string(0)?;
    let trimmed = url.trim();
    if animation::is_temporary_id(trimmed) || animation::is_animation_clip_id(trimmed) {
        let clip = with_world(lua, |w| animation::retrieve_animation_clip(w, trimmed))
            .ok_or_else(|| {
                ScriptError(format!(
                    "AnimationClipProvider:GetAnimationClipAsync() failed: no AnimationClip is registered as {url}"
                ))
            })?;
        hold_animation_clip(lua, trimmed, clip)?;
        return ret_instance(lua, Some(clip));
    }
    let asset = match rook_content::ContentRef::parse(&url) {
        Some(rook_content::ContentRef::Asset { id, .. }) => i64::try_from(id).ok(),
        _ => None,
    };
    let Some(asset) = asset else {
        return Err(ScriptError(format!(
            "AnimationClipProvider:GetAnimationClipAsync() failed: \"{url}\" is not an animation content id"
        )));
    };
    let helper: Function = lua.named_registry_value("rook.get_animation_clip")?;
    Ok(Outcome::Call(
        helper,
        MultiValue::from_vec(vec![LuaValue::Number(asset as f64)]),
    ))
}

fn get_clip_evaluator_async(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let arg = a.get(0);
    let url = match arg {
        LuaValue::String(_) | LuaValue::Integer(_) | LuaValue::Number(_) => a.string(0)?,
        _ => return Err(a.cast_error(0, "ContentId")),
    };
    if animation::is_temporary_id(&url) {
        return Err(ScriptError(format!(
            "AnimationClipProvider:GetClipEvaluatorAsync() failed: no AnimationClip is registered as {url}"
        )));
    }
    match rook_content::ContentRef::parse(&url) {
        Some(rook_content::ContentRef::Asset { id, .. }) if i64::try_from(id).is_ok() => {
            Err(ScriptError(
                "AnimationClipProvider:GetClipEvaluatorAsync is not implemented in Rook yet".into(),
            ))
        }
        None if matches!(arg, LuaValue::String(_)) => Err(ScriptError(
            "AnimationClipProvider:GetClipEvaluatorAsync is not currently enabled".into(),
        )),
        _ => Err(ScriptError(format!(
            "AnimationClipProvider:GetClipEvaluatorAsync() failed: \"{url}\" is not an animation content id"
        ))),
    }
}
