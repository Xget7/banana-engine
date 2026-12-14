//! AnimationTrack's methods, and firing what tracks reach as the
//! Animators step.

use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;

use crate::animation::track::{DEFAULT_FADE, Event, Track};
use crate::api::instance::push_instance;
use crate::api::methods::RawMethod;
use crate::api::signal::LSignal;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::{SignalKey, SignalKind};
use crate::runtime::threads::fire;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "AnimationTrack" {
        return None;
    }
    Some(match name {
        "Play" => play,
        "Stop" => stop,
        "AdjustSpeed" => adjust_speed,
        "AdjustWeight" => adjust_weight,
        "GetMarkerReachedSignal" => marker_signal,
        "GetTimeOfKeyframe" => time_of_keyframe,
        _ => return None,
    })
}

/// Run `f` on the track; a track Rook didn't load (none can be made
/// otherwise) does nothing.
fn with_track<R>(lua: &Lua, this: InstanceId, f: impl FnOnce(&mut Track) -> R) -> Option<R> {
    with_world(lua, |w| w.animation.tracks.get_mut(&this).map(f))
}

/// `Play(fadeTime, weight, speed)`, with the API dump's defaults. A track
/// that starts fires `AnimationPlayed` on its Animator and on the
/// Humanoid or AnimationController holding it (Inference: the deprecated
/// events fire with the Animator's).
fn play(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let fade = a.number_or(0, DEFAULT_FADE)?;
    let weight = a.number_or(1, 1.0)?;
    let speed = a.number_or(2, 1.0)?;
    let started = with_track(lua, this, |t| {
        t.play(fade, weight, speed).then_some(t.animator)
    });
    if let Some(Some(animator)) = started {
        let holder = with_world(lua, |w| w.dom.parent(animator));
        let track = LuaValue::UserData(push_instance(lua, this)?);
        for target in std::iter::once(animator).chain(holder) {
            fire(
                lua,
                &SignalKey::event(target, "AnimationPlayed"),
                std::slice::from_ref(&track),
            );
        }
    }
    Outcome::ret(lua, ())
}

/// `Stop(fadeTime)`: `Stopped` fires now; `Ended` once the weight has
/// faded out (creator-docs AnimationTrack.Stopped and Ended).
fn stop(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let fade = a.number_or(0, DEFAULT_FADE)?;
    if with_track(lua, this, |t| t.stop(fade)) == Some(true) {
        fire(lua, &SignalKey::event(this, "Stopped"), &[]);
    }
    Outcome::ret(lua, ())
}

fn adjust_speed(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let speed = a.number_or(0, 1.0)?;
    with_track(lua, this, |t| t.speed = speed);
    Outcome::ret(lua, ())
}

fn adjust_weight(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let weight = a.number_or(0, 1.0)?;
    let fade = a.number_or(1, DEFAULT_FADE)?;
    with_track(lua, this, |t| t.adjust_weight(weight, fade));
    Outcome::ret(lua, ())
}

/// `GetMarkerReachedSignal(name)`: fires with the marker's `Value` when
/// the track passes a KeyframeMarker of that name (creator-docs).
fn marker_signal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    Outcome::ret(
        lua,
        LSignal {
            instance: this,
            kind: SignalKind::Marker(name),
        },
    )
}

/// `GetTimeOfKeyframe(name)`: the first keyframe of that name's time.
/// Inference: the error for a name the clip lacks, and for a clip that
/// hasn't loaded.
fn time_of_keyframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let time = with_world(lua, |w| w.animation.track_clip(this)?.time_of(&name));
    match time {
        Some(t) => Outcome::ret(lua, t),
        None => Err(ScriptError(format!(
            "Could not find a keyframe by that name: {name}"
        ))),
    }
}

/// Fire what the tracks reached this step, in order.
pub(crate) fn fire_events(lua: &Lua, events: Vec<(InstanceId, Event)>) {
    for (track, event) in events {
        match event {
            Event::KeyframeReached(name) => {
                let name = match lua.create_string(&name) {
                    Ok(s) => LuaValue::String(s),
                    Err(_) => continue,
                };
                fire(lua, &SignalKey::event(track, "KeyframeReached"), &[name]);
            }
            Event::Marker { name, value } => {
                let value = match lua.create_string(&value) {
                    Ok(s) => LuaValue::String(s),
                    Err(_) => continue,
                };
                let key = SignalKey {
                    instance: track,
                    kind: SignalKind::Marker(name),
                };
                fire(lua, &key, &[value]);
            }
            Event::DidLoop => fire(lua, &SignalKey::event(track, "DidLoop"), &[]),
            Event::Stopped => fire(lua, &SignalKey::event(track, "Stopped"), &[]),
            Event::Ended => fire(lua, &SignalKey::event(track, "Ended"), &[]),
        }
    }
}
