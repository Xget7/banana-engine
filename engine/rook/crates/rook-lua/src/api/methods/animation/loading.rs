//! Loading tracks: `LoadAnimation` on an Animator, or on the Humanoid or
//! AnimationController that holds one, and the tracks playing on each.

use mlua::{Function, Lua, MultiValue, Value as LuaValue};
use rook_dom::InstanceId;

use crate::animation::{self, track::Track};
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
        ("Humanoid" | "AnimationController", "GetPlayingAnimationTracks") => {
            |lua, this, a| match animator_of(lua, this, false)? {
                Some(animator) => playing_tracks(lua, animator, a),
                None => ret_instances(lua, &[]),
            }
        }
        (
            "KeyframeSequenceProvider",
            "RegisterKeyframeSequence" | "RegisterActiveKeyframeSequence",
        ) => register,
        ("KeyframeSequenceProvider", "GetKeyframeSequenceAsync") => get_keyframe_sequence_async,
        ("AnimationClipProvider", "RegisterAnimationClip") => register_animation_clip,
        ("AnimationClipProvider", "RegisterActiveAnimationClip") => register_active_animation_clip,
        ("AnimationClipProvider", "GetAnimationClipAsync") => get_animation_clip_async,
        (
            "KeyframeSequenceProvider" | "AnimationClipProvider",
            "GetAnimations" | "GetAnimationsAsync",
        ) => get_animations,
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

/// `RegisterKeyframeSequence(sequence)`: an id an Animation can name to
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
    if let Some(id) = animation::registered_id(&url) {
        let sequence = with_world(lua, |w| animation::retrieve(w, id)).ok_or_else(|| {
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
    let _user = a.number(0)?;
    let page = pages::create_values(lua, "InventoryPages", Vec::new(), 10)?;
    Outcome::ret(lua, page)
}

/// `RegisterAnimationClip(clip)`: an id an Animation can name to play the
/// clip as it is now (creator-docs AnimationClipProvider).
fn register_animation_clip(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(clip) = a.object_of(lua, 0, "AnimationClip")? else {
        return Err(ScriptError("Unable to cast value to Object".into()));
    };
    Outcome::ret(lua, with_world(lua, |w| animation::register(w, clip)))
}

/// `RegisterActiveAnimationClip(clip)`: the same, under an `active://` id
/// (creator-docs AnimationClipProvider).
fn register_active_animation_clip(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(clip) = a.object_of(lua, 0, "AnimationClip")? else {
        return Err(ScriptError("Unable to cast value to Object".into()));
    };
    Outcome::ret(
        lua,
        with_world(lua, |w| animation::register_active(w, clip)),
    )
}

/// `GetAnimationClipAsync(assetId)`: a fresh copy of a registered clip, or
/// the AnimationClip an animation asset holds (creator-docs
/// AnimationClipProvider). Every registered call copies, so changing a
/// returned clip changes no other.
fn get_animation_clip_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let url = a.string(0)?;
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
