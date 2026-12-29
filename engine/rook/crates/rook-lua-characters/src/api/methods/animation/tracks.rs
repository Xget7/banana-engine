//! AnimationTrack's methods, and firing what tracks reach as the
//! Animators step.

use crate::characters_area::AT;
use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;

use crate::animation::replication::{TrackChange, reaches_clients};
use crate::animation::track::{DEFAULT_FADE, Event, ParameterKey, Track};
use crate::api::instance::push_instance;
use crate::api::methods::RawMethod;
use crate::api::signal::LSignal;
use crate::runtime::ctx::args::{Args, display_value, is_bare_userdata, number_of};
use crate::runtime::ctx::convert::datatype_value;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::{SignalKey, SignalKind};
use crate::runtime::threads::fire;
use crate::runtime::world::MessageType;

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
        "GetParameter" => get_parameter,
        "GetParameterDefaults" => parameter_defaults,
        "SetParameter" => set_parameter,
        "GetTargetNames" => get_target_names,
        "GetTargetInstance" => get_target_instance,
        "SetTargetInstance" => set_target_instance,
        _ => return None,
    })
}

/// Run `f` on the track; a track Rook didn't load (none can be made
/// otherwise) does nothing.
fn with_track<R>(lua: &Lua, this: InstanceId, f: impl FnOnce(&mut Track) -> R) -> Option<R> {
    with_world(lua, |w| w.area[AT].animation.tracks.get_mut(&this).map(f))
}

/// `Play(fadeTime, weight, speed)`, with the API dump's defaults. It fires
/// `AnimationPlayed` on the track's Animator and on the Humanoid or
/// AnimationController holding it (Inference: the deprecated events fire
/// with the Animator's).
fn play(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let fade = a.number_or(0, DEFAULT_FADE)?;
    let weight = a.number_or(1, 1.0)?;
    let speed = a.number_or(2, 1.0)?;
    start(lua, this, fade, weight, speed)?;
    Outcome::ret(lua, ())
}

pub(super) fn start(
    lua: &Lua,
    this: InstanceId,
    fade: f64,
    weight: f64,
    speed: f64,
) -> ApiResult<bool> {
    let started = with_world(lua, |w| {
        let a = &mut w.area[AT].animation;
        let track = a.tracks.get_mut(&this)?;
        track.play(fade, weight, speed);
        let animator = track.animator;
        track.sent = reaches_clients(&w.dom, animator);
        if track.sent
            && let Some(play) = a.play_of(this, 0.0)
        {
            a.record(this, play);
        }
        Some(animator)
    });
    if let Some(animator) = started {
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
    Ok(started.is_some())
}

/// `Stop(fadeTime)`: `Stopped` fires now; `Ended` once the weight has
/// faded out (creator-docs AnimationTrack.Stopped and Ended).
fn stop(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let fade = a.number_or(0, DEFAULT_FADE)?;
    halt(lua, this, fade);
    Outcome::ret(lua, ())
}

pub(super) fn halt(lua: &Lua, this: InstanceId, fade: f64) {
    let change = TrackChange::Stop { fade: fade as f32 };
    if changed(lua, this, change, |t| t.stop(fade)) == Some(true) {
        fire(lua, &SignalKey::event(this, "Stopped"), &[]);
    }
}

pub(super) fn changed<R>(
    lua: &Lua,
    this: InstanceId,
    change: TrackChange,
    f: impl FnOnce(&mut Track) -> R,
) -> Option<R> {
    with_world(lua, |w| {
        let a = &mut w.area[AT].animation;
        let result = a.tracks.get_mut(&this).map(f)?;
        a.record(this, change);
        Some(result)
    })
}

fn adjust_speed(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let speed = a.number_or(0, 1.0)?;
    let change = TrackChange::Speed(speed as f32);
    changed(lua, this, change, |t| t.speed = speed);
    Outcome::ret(lua, ())
}

fn adjust_weight(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let weight = a.number_or(0, 1.0)?;
    let fade = a.number_or(1, DEFAULT_FADE)?;
    let change = TrackChange::Weight {
        weight: weight as f32,
        fade: fade as f32,
    };
    changed(lua, this, change, |t| t.adjust_weight(weight, fade));
    Outcome::ret(lua, ())
}

/// `GetMarkerReachedSignal(name)`: fires with the marker's `Value` when
/// the track passes a KeyframeMarker of that name (creator-docs).
fn marker_signal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = match a.get(0) {
        v if is_bare_userdata(v) => "nil".to_owned(),
        _ => a.string(0)?,
    };
    Outcome::ret(
        lua,
        LSignal {
            instance: this,
            kind: SignalKind::Marker(name),
        },
    )
}

/// `GetTimeOfKeyframe(name)`: the first keyframe of that name's time.
fn time_of_keyframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let time = with_world(lua, |w| {
        w.area[AT]
            .animation
            .arrived_clip(this, w.scheduler.frame(), w.is_client)
            .map(|clip| clip.time_of(&name))
    });
    match time {
        Some(Some(t)) => Outcome::ret(lua, t),
        Some(None) => Err(ScriptError(
            "Could not find a keyframe by that name!".into(),
        )),
        None => Err(ScriptError(
            "Invalid operation for this animation format.".into(),
        )),
    }
}

fn parameter_key(lua: &Lua, a: &Args) -> ApiResult<ParameterKey> {
    Ok(match a.get(0) {
        LuaValue::Nil => return Err(a.missing(0)),
        LuaValue::String(s) => ParameterKey::Name(s.to_string_lossy()),
        LuaValue::Boolean(_) | LuaValue::Integer(_) | LuaValue::Number(_) => {
            ParameterKey::Name(display_value(lua, a.get(0)))
        }
        LuaValue::Table(_) => ParameterKey::Table,
        LuaValue::Function(_) => ParameterKey::Function,
        LuaValue::Thread(_) => ParameterKey::Thread,
        LuaValue::Vector(v) => ParameterKey::Components([v.x(), v.y(), v.z()].map(f32::to_bits)),
        LuaValue::UserData(u) => match datatype_value(u) {
            Some(Value::Color3(c)) => ParameterKey::Components([c.r, c.g, c.b].map(f32::to_bits)),
            Some(Value::CFrame(c)) => ParameterKey::Frame(c.components().map(f32::to_bits)),
            _ => ParameterKey::UserData,
        },
        LuaValue::Buffer(b) => ParameterKey::BufferLength(b.len()),
        _ => ParameterKey::Other,
    })
}

fn get_parameter(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = parameter_key(lua, a)?;
    let value = with_track(lua, this, |t| t.parameter(&key).cloned()).flatten();
    Outcome::ret(lua, value.unwrap_or(LuaValue::Nil))
}

/// `GetParameterDefaults()`: the animation graph's defaults, which Rook has
/// none of: it reads KeyframeSequences, never an animation graph
/// (creator-docs: an Animation that is not a graph has no defaults).
fn parameter_defaults(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, lua.create_table()?)
}

fn set_parameter(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = parameter_key(lua, a)?;
    if let Some(value) = parameter_value(lua, &key, a)? {
        with_track(lua, this, |t| t.set_parameter(key, value));
    }
    Outcome::ret(lua, ())
}

fn parameter_value(lua: &Lua, key: &ParameterKey, a: &Args) -> ApiResult<Option<LuaValue>> {
    let v = a.get(1);
    if v.is_nil() {
        return Err(a.missing(1));
    }
    Ok(match v {
        LuaValue::Integer(_) | LuaValue::Number(_) => {
            let n = number_of(v).unwrap_or(0.0);
            if n.is_finite() {
                Some(v.clone())
            } else {
                let key = match key {
                    ParameterKey::Name(name) => name.as_str(),
                    _ => "",
                };
                with_world(lua, |w| {
                    w.push_log(
                        MessageType::Warning,
                        format!(
                            "AnimationTrack:SetParameter: parameter \"{key}\" must be finite; using 0"
                        ),
                    )
                });
                Some(LuaValue::Number(0.0))
            }
        }
        LuaValue::Boolean(_)
        | LuaValue::String(_)
        | LuaValue::Vector(_)
        | LuaValue::UserData(_) => Some(v.clone()),
        _ => None,
    })
}

fn unavailable(method: &str) -> ApiResult<Outcome> {
    Err(ScriptError(format!(
        "AnimationTrack:{method} is not available yet!"
    )))
}

fn get_target_names(_: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    unavailable("GetTargetNames")
}

fn get_target_instance(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.string(0)?;
    unavailable("GetTargetInstance")
}

fn set_target_instance(_: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.string(0)?;
    a.object(1)?;
    unavailable("SetTargetInstance")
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
