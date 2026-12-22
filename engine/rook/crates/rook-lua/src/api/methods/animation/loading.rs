//! Loading tracks: `LoadAnimation` on an Animator, or on the Humanoid or
//! AnimationController that holds one, and the tracks playing on each.

use mlua::{Function, Lua, MultiValue, Table, Value as LuaValue};
use rook_dom::InstanceId;

use crate::animation::{self, track::Track};
use crate::api::instance::push_instance;
use crate::api::methods::web::pages;
use crate::api::methods::{RawMethod, mutate, ret_instance, ret_instances};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Animator", "LoadAnimation") => load_animation,
        ("Humanoid", "LoadAnimation" | "loadAnimation")
        | ("AnimationController", "LoadAnimation") => |lua, this, a| {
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
        ("KeyframeSequenceProvider", "RegisterKeyframeSequence") => {
            |lua, _, a| register_content(lua, a, "KeyframeSequence")
        }
        ("KeyframeSequenceProvider", "RegisterActiveKeyframeSequence") => register,
        ("KeyframeSequenceProvider", "GetKeyframeSequenceAsync") => get_keyframe_sequence_async,
        ("AnimationClipProvider", "RegisterAnimationClip") => {
            |lua, _, a| register_content(lua, a, "AnimationClip")
        }
        ("AnimationClipProvider", "RegisterActiveAnimationClip") => register_active_animation_clip,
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

/// Tracks load only for objects in the DataModel. Inference: the wording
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

/// `LoadAnimation(animation)`: a new AnimationTrack, named as the
/// Animation (Inference), with no parent. Its clip starts loading now.
fn load_animation(lua: &Lua, animator: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(animation) = a.object_of(lua, 0, "Animation")? else {
        return Err(ScriptError("Unable to cast value to Object".into()));
    };
    let track = load_track(lua, animator, animation)?;
    ret_instance(lua, Some(track))
}

pub(super) fn load_track(
    lua: &Lua,
    animator: InstanceId,
    animation: InstanceId,
) -> ApiResult<InstanceId> {
    in_game(lua, animator)?;
    with_world(lua, |w| -> Result<InstanceId, rook_dom::DomError> {
        let track = w.dom.create_by_name("AnimationTrack")?;
        let name = w.dom.name(animation).to_owned();
        w.dom.set_name(track, name)?;
        let id = animation::animation_id(&w.dom, animation).unwrap_or_default();
        let key = animation::clip_key(&w.dom, animation);
        if let Some(key) = key {
            animation::request(w, key);
        }
        let a = &mut w.animation;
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
        let a = &w.animation;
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

/// `RegisterActiveKeyframeSequence(sequence)`: an id an Animation can name to
/// play the sequence as it is now (creator-docs KeyframeSequenceProvider).
fn register(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(sequence) = a.object_of(lua, 0, "KeyframeSequence")? else {
        return Err(ScriptError("Unable to cast value to Object".into()));
    };
    let id = with_world(lua, |w| animation::register(w, sequence));
    Outcome::ret(lua, id)
}

/// `GetKeyframeSequenceAsync(assetId)`: the KeyframeSequence an animation
/// asset holds, or a fresh copy of one a registered temporary id names
/// (creator-docs KeyframeSequenceProvider). Every call copies, so changing
/// a returned sequence changes no other.
fn get_keyframe_sequence_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let url = a.string(0)?;
    let trimmed = url.trim();
    let temporary = animation::registered_id(trimmed);
    if temporary.is_some() || animation::is_animation_clip_id(trimmed) {
        let sequence = with_world(lua, |w| match temporary {
            Some(id) => animation::retrieve(w, id),
            None => animation::retrieve_keyframe_sequence(w, trimmed),
        })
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
    let (id, stored) = with_world(lua, |w| animation::register_animation_clip(w, clip));
    hold_animation_clip(lua, &id, stored)?;
    Outcome::ret(lua, id)
}

fn hold_animation_clip(lua: &Lua, id: &str, clip: InstanceId) -> ApiResult<()> {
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

fn register_active_animation_clip(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(_clip) = a.object_of(lua, 0, "AnimationClip")? else {
        return Err(ScriptError("Unable to cast value to Object".into()));
    };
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
    if animation::is_animation_clip_id(trimmed) {
        let clip = with_world(lua, |w| animation::retrieve_animation_clip(w, trimmed))
            .ok_or_else(|| {
                ScriptError(format!(
                    "AnimationClipProvider:GetAnimationClipAsync() failed: no AnimationClip is registered as {url}"
                ))
            })?;
        hold_animation_clip(lua, trimmed, clip)?;
        return ret_instance(lua, Some(clip));
    }
    if let Some(id) = animation::registered_id(&url).or_else(|| animation::active_id(&url)) {
        let clip = with_world(lua, |w| animation::retrieve(w, id)).ok_or_else(|| {
            ScriptError(format!(
                "AnimationClipProvider:GetAnimationClipAsync() failed: no AnimationClip is registered as {url}"
            ))
        })?;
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

fn get_clip_evaluator_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let arg = a.get(0);
    let url = match arg {
        LuaValue::String(_) | LuaValue::Integer(_) | LuaValue::Number(_) => a.string(0)?,
        _ => return Err(a.cast_error(0, "ContentId")),
    };
    if let Some(id) = animation::registered_id(&url).or_else(|| animation::active_id(&url)) {
        let registered = with_world(lua, |w| {
            w.animation
                .registered
                .get(&id)
                .is_some_and(|&source| !w.dom.is_destroyed(source))
        });
        if registered {
            return Err(ScriptError(
                "AnimationClipProvider:GetClipEvaluatorAsync is not currently enabled".into(),
            ));
        }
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
