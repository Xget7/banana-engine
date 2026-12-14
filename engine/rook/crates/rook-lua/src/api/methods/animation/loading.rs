//! Loading tracks: `LoadAnimation` on an Animator, or on the Humanoid or
//! AnimationController that holds one, and the tracks playing on each.

use mlua::Lua;
use rook_dom::InstanceId;

use crate::animation::{self, track::Track};
use crate::api::methods::{RawMethod, mutate, ret_instance, ret_instances};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Animator", "LoadAnimation") => load_animation,
        ("Humanoid", "LoadAnimation" | "loadAnimation")
        | ("AnimationController", "LoadAnimation") => |lua, this, a| {
            in_game(lua, this)?;
            let animator = animator_of(lua, this, true)?.expect("made when missing");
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

/// `LoadAnimation(animation)`: a new AnimationTrack, named as the
/// Animation (Inference), with no parent. Its clip starts loading now.
fn load_animation(lua: &Lua, animator: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(animation) = a.object_of(lua, 0, "Animation")? else {
        return Err(ScriptError("Unable to cast value to Object".into()));
    };
    in_game(lua, animator)?;
    let track = with_world(lua, |w| -> Result<InstanceId, rook_dom::DomError> {
        let track = w.dom.create_by_name("AnimationTrack")?;
        let name = w.dom.name(animation).to_owned();
        w.dom.set_name(track, name)?;
        let key = animation::clip_key(&w.dom, animation);
        if let Some(key) = key {
            animation::request(w, key);
        }
        let a = &mut w.animation;
        a.tracks.insert(track, Track::new(animator, animation, key));
        a.animators.entry(animator).or_default().push(track);
        Ok(track)
    })
    .map_err(ScriptError::from)?;
    ret_instance(lua, Some(track))
}

/// `GetPlayingAnimationTracks()`: the tracks playing now, in load order;
/// one fading out after `Stop` no longer counts (Inference).
fn playing_tracks(lua: &Lua, animator: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let tracks = with_world(lua, |w| {
        let a = &w.animation;
        (a.tracks_of(&w.dom, animator).into_iter())
            .filter(|t| a.tracks.get(t).is_some_and(|t| t.playing))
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
