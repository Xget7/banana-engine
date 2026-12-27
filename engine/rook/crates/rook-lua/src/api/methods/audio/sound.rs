//! Sound's methods, by the rules observed in Studio 0.743
//! (`docs/behavior/audio/sound-api.md`, conformance case `content/sound_api`).
//!
//! The engine (`rook-engine`'s `sounds`) loads the file, moves
//! `TimePosition` on and fires `Loaded`, `Ended` and `DidLoop`; these only
//! change state and fire the events a call fires.

use mlua::{Lua, Value as LuaValue};
use rook_dom::{DomError, InstanceId};
use rook_reflection::database;
use rook_types::Value;

use crate::api::instance::push_instance;
use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::Listener;
use crate::runtime::world::World;
use crate::space_area::SPACE;
use crate::types::LCFrame;

/// The `soundId` the Sound events pass: the `SoundId` string.
pub(crate) fn sound_id(w: &World, id: InstanceId) -> String {
    w.dom
        .content_property(id, "AudioContent")
        .unwrap_or_default()
}

fn region_start(w: &World, id: InstanceId) -> f64 {
    if w.dom.bool_property(id, "PlaybackRegionsEnabled") != Some(true) {
        return 0.0;
    }
    w.dom
        .number_range_property(id, "PlaybackRegion")
        .filter(|r| r.min != r.max)
        .map_or(0.0, |r| f64::from(r.min).max(0.0))
}

fn playing(w: &World, id: InstanceId) -> bool {
    w.dom.bool_property(id, "Playing") == Some(true)
}

/// Fire `event` with the sound's id, then apply `change`: Studio fires the
/// method's event before `Changed` for `Playing`. A sound with no
/// `SoundId` outside the DataModel fires none.
fn fire_then(
    lua: &Lua,
    this: InstanceId,
    event: &'static str,
    change: impl FnOnce(&mut World) -> Result<(), DomError>,
) -> ApiResult<Outcome> {
    let (id, detached) = with_world(lua, |w| {
        let root = w.dom.root();
        (sound_id(w, this), !w.dom.is_ancestor_of(root, this))
    });
    if !(id.is_empty() && detached) {
        fire(
            lua,
            &SignalKey::event(this, event),
            &[LuaValue::String(lua.create_string(&id)?)],
        );
    }
    mutate(lua, change)?;
    Outcome::ret(lua, ())
}

/// Plays from the last `TimePosition` a script set (0 if none, or since
/// `Stop`), restarting a sound already playing; `Played` fires only when
/// it wasn't playing.
pub(super) fn sound_play(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let was_playing = with_world(lua, |w| playing(w, this));
    let restart = |w: &mut World| {
        let control = w.sounds.entry(this).or_default();
        control.loops = 0;
        let start = control.start;
        let start = start.max(region_start(w, this));
        w.dom
            .set_property_by_name(this, "TimePosition", Value::Float64(start))?;
        w.dom
            .set_property_by_name(this, "Playing", Value::Bool(true))
    };
    if was_playing {
        mutate(lua, restart)?;
        return Outcome::ret(lua, ());
    }
    fire_then(lua, this, "Played", restart)
}

/// Stops and rewinds a playing sound; does nothing to one that isn't
/// playing (a paused sound keeps its place).
pub(super) fn sound_stop(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if !with_world(lua, |w| playing(w, this)) {
        return Outcome::ret(lua, ());
    }
    fire_then(lua, this, "Stopped", |w| {
        w.sounds.entry(this).or_default().start = 0.0;
        w.dom
            .set_property_by_name(this, "Playing", Value::Bool(false))?;
        w.dom
            .set_property_by_name(this, "TimePosition", Value::Float64(0.0))
    })
}

/// Pauses a playing sound where it is.
pub(super) fn sound_pause(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if !with_world(lua, |w| playing(w, this)) {
        return Outcome::ret(lua, ());
    }
    fire_then(lua, this, "Paused", |w| {
        w.dom
            .set_property_by_name(this, "Playing", Value::Bool(false))
    })
}

/// Plays a sound that isn't playing from where it is.
pub(super) fn sound_resume(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if with_world(lua, |w| playing(w, this)) {
        return Outcome::ret(lua, ());
    }
    fire_then(lua, this, "Resumed", |w| {
        w.dom
            .set_property_by_name(this, "Playing", Value::Bool(true))
    })
}

/// `SoundService:SetListener`: where 3D sounds are heard from
/// (creator-docs; `Enum.ListenerType` Camera, CFrame, ObjectPosition,
/// ObjectCFrame).
pub(super) fn set_listener(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let e = database()
        .enum_by_name("ListenerType")
        .expect("ListenerType enum");
    let kind = crate::types::enums::coerce(lua, a.get(0), e.id).map_err(ScriptError)?;
    // The listener is a Tuple, not an Object: missing, nil and other values
    // each have their own message (measured).
    let object = || -> ApiResult<InstanceId> {
        if a.len() < 2 {
            return Err(ScriptError(
                "SoundService:SetListener called with an incorrect argument.".into(),
            ));
        }
        a.opt_instance(1).ok().flatten().ok_or_else(|| {
            ScriptError("SoundService:SetListener value given is not a valid instance".into())
        })
    };
    let listener = match e.item_name(kind) {
        Some("CFrame") => Listener::CFrame(a.userdata::<LCFrame>(1, "CFrame")?.0),
        Some("ObjectPosition") => Listener::ObjectPosition(object()?),
        Some("ObjectCFrame") => Listener::ObjectCFrame(object()?),
        _ => Listener::Camera,
    };
    with_world(lua, |w| w.listener = listener);
    Outcome::ret(lua, ())
}

/// `SoundService:GetListener`: the type and what goes with it (nil for
/// Camera), as set.
pub(super) fn get_listener(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let listener = with_world(lua, |w| w.listener);
    let (kind, value) = match listener {
        Listener::Camera => ("Camera", LuaValue::Nil),
        Listener::CFrame(c) => (
            "CFrame",
            LuaValue::UserData(lua.create_userdata(LCFrame(c))?),
        ),
        Listener::ObjectPosition(i) => {
            ("ObjectPosition", LuaValue::UserData(push_instance(lua, i)?))
        }
        Listener::ObjectCFrame(i) => ("ObjectCFrame", LuaValue::UserData(push_instance(lua, i)?)),
    };
    let item = crate::types::enums::named_item(lua, "ListenerType", kind)?;
    Outcome::ret(lua, (item, value))
}

/// `SoundService:PlayLocalSound`: the sound plays once from the start for
/// this DataModel alone, wherever it is (creator-docs), changing nothing
/// scripts see: no `Playing`, `TimePosition` or events (Confirmed). On a
/// server it is an error. The engine plays it (`rook-engine`'s `sounds`).
pub(super) fn play_local_sound(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !with_world(lua, |w| w.is_client) {
        return Err(ScriptError(
            "SoundService:PlayLocalSound only works on a client.".into(),
        ));
    }
    let sound = a.opt_instance(0)?;
    let sound = sound
        .filter(|&s| with_world(lua, |w| w.dom.is_a(s, "Sound")))
        .ok_or_else(|| ScriptError("SoundService:PlayLocalSound expects a Sound object.".into()))?;
    with_world(lua, |w| w.local_sounds.push(sound));
    Outcome::ret(lua, ())
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Sound", "Play") => sound_play,
        ("Sound", "Resume") => sound_resume,
        ("Sound", "Stop") => sound_stop,
        ("Sound", "Pause") => sound_pause,
        ("SoundService", "SetListener") => set_listener,
        ("SoundService", "GetListener") => get_listener,
        ("SoundService", "PlayLocalSound") => play_local_sound,
        _ => return None,
    })
}

pub(crate) fn show_file(
    w: &mut World,
    id: InstanceId,
    before: Option<&str>,
) -> Result<Option<String>, DomError> {
    let url = w.dom.content_property(id, "AudioContent");
    let player = w.dom.class_name(id) == "AudioPlayer";
    let loads =
        w.dom.is_a(id, "Sound") || player && w.dom.bool_property(id, "AutoLoad") != Some(false);
    if !loads || url.as_deref() == before {
        return Ok(None);
    }
    let file = url
        .as_deref()
        .and_then(rook_content::ContentRef::parse)
        .filter(|_| w.dom.is_ancestor_of(w.dom.root(), id));
    let audio = file.as_ref().and_then(|r| {
        if let Some(audio) = w.area[SPACE].audio.files.get(r) {
            return Some(audio.clone());
        }
        let audio = w.area[SPACE]
            .audio
            .built_in
            .as_ref()
            .filter(|_| player)?
            .local_sound(r)?;
        w.area[SPACE].audio.files.insert(r.clone(), audio.clone());
        Some(audio)
    });
    let length = audio.as_ref().map(|audio| audio.seconds());
    let ready = if player { "IsReady" } else { "IsLoaded" };
    w.dom
        .set_property_by_name(id, ready, Value::Bool(length.is_some()))?;
    w.dom
        .set_property_by_name(id, "TimeLength", Value::Float64(length.unwrap_or(0.0)))?;
    if player {
        match audio {
            Some(audio) => _ = w.area[SPACE].audio.waveforms.insert(id, audio),
            None => _ = w.area[SPACE].audio.waveforms.remove(&id),
        }
        return Ok(None);
    }
    let shown = file.filter(|_| length.is_some());
    Ok(shown.and_then(|r| {
        w.area[SPACE].audio.shown.insert(id, r);
        url
    }))
}

pub(crate) fn show_built_in(w: &mut World, id: InstanceId) -> Result<(), DomError> {
    let built_in = w.area[SPACE].audio.built_in.is_some()
        && w.dom.class_name(id) == "AudioPlayer"
        && w.dom
            .content_property(id, "AudioContent")
            .is_some_and(|url| url.starts_with("rbxasset://"));
    if built_in {
        show_file(w, id, None)?;
    }
    Ok(())
}

pub(crate) fn fire_loaded(lua: &Lua, id: InstanceId, url: &str) -> mlua::Result<()> {
    let url = LuaValue::String(lua.create_string(url)?);
    fire(lua, &SignalKey::event(id, "Loaded"), &[url]);
    Ok(())
}
