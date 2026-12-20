//! AnimationTrack's methods, and firing what tracks reach as the
//! Animators step.

use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;

use crate::animation::track::{DEFAULT_FADE, Event, Track};
use crate::api::instance::push_instance;
use crate::api::methods::RawMethod;
use crate::api::signal::LSignal;
use crate::runtime::ctx::args::{Args, number_of, type_name};
use crate::runtime::ctx::convert::{datatype_value, from_lua_vector, to_lua};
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
    Ok(started.flatten().is_some())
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

/// `GetParameter(key)`: the value `SetParameter` last set, or nil
/// (creator-docs AnimationTrack:GetParameter).
fn get_parameter(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = a.string(0)?;
    let value = with_track(lua, this, |t| t.parameter(&key).cloned()).flatten();
    match value {
        Some(value) => Outcome::ret(lua, to_lua(lua, &value, None)?),
        None => Outcome::ret(lua, LuaValue::Nil),
    }
}

/// `GetParameterDefaults()`: the animation graph's defaults, which Rook has
/// none of: it reads KeyframeSequences, never an animation graph
/// (creator-docs: an Animation that is not a graph has no defaults).
fn parameter_defaults(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, lua.create_table()?)
}

/// `SetParameter(key, value)`: nil clears the key and a value set before a
/// graph loads is kept for when it does (creator-docs
/// AnimationTrack:SetParameter).
fn set_parameter(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = a.string(0)?;
    let value = parameter_value(lua, &key, a.get(1))?;
    with_track(lua, this, |t| t.set_parameter(key, value));
    Outcome::ret(lua, ())
}

/// A `SetParameter` value as a stored one: nil clears it, and each type a
/// property can hold is kept. A non-finite number becomes 0 with a warning
/// (creator-docs AnimationTrack:SetParameter; Inference: the warning's
/// wording).
fn parameter_value(lua: &Lua, key: &str, v: &LuaValue) -> ApiResult<Option<Value>> {
    Ok(match v {
        LuaValue::Nil => None,
        LuaValue::Boolean(b) => Some(Value::Bool(*b)),
        LuaValue::Integer(_) | LuaValue::Number(_) => {
            let n = number_of(v).unwrap_or(0.0);
            if n.is_finite() {
                Some(Value::Float64(n))
            } else {
                with_world(lua, |w| {
                    w.push_log(
                        MessageType::Warning,
                        format!(
                            "AnimationTrack:SetParameter: parameter \"{key}\" must be finite; using 0"
                        ),
                    )
                });
                Some(Value::Float64(0.0))
            }
        }
        LuaValue::String(s) => Some(Value::String(s.to_string_lossy())),
        LuaValue::Vector(v) => Some(Value::Vector3(from_lua_vector(*v))),
        LuaValue::UserData(u) => {
            if let Ok(item) = u.borrow::<crate::types::enums::LEnumItem>() {
                Some(Value::EnumItem {
                    enum_type: rook_reflection::database()
                        .enum_info(item.enum_id)
                        .name
                        .to_owned(),
                    value: item.value,
                })
            } else {
                match datatype_value(u) {
                    Some(value) => Some(value),
                    None => return Err(unsupported_parameter(v)),
                }
            }
        }
        other => return Err(unsupported_parameter(other)),
    })
}

fn unsupported_parameter(v: &LuaValue) -> ScriptError {
    ScriptError(format!(
        "{} is not a supported parameter type",
        type_name(v)
    ))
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
