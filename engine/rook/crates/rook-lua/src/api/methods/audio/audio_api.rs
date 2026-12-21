//! The audio API's methods (`docs/behavior/audio/audio-api.md`; observed in
//! Studio 0.742 unless marked). The engine (`rook-engine`'s `sounds`)
//! loads AudioPlayers' files, moves `TimePosition` on, fires `Ended` and
//! `Looped`, and measures AudioAnalyzers; these change state.

use mlua::Table;

use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;

use crate::api::methods::{RawMethod, mutate, ret_instances};
use crate::audio_api;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::Scheduled;

/// `Play(atTime)` and `Stop(atTime)`: at once without a time, from where
/// `TimePosition` is (`Stop` keeps it; `Play` on a playing player does
/// nothing). With one, scheduled against `SoundService:GetMixerTime`,
/// returning an id for `Cancel`; servers refuse that.
fn play_or_stop(lua: &Lua, this: InstanceId, a: &Args, play: bool) -> ApiResult<Outcome> {
    let Some(at) = a.opt_number(0)? else {
        mutate(lua, |w| audio_api::set_playing(w, this, play))?;
        // An explicit nil (observed: `log(p:Play())` printed "nil").
        return Outcome::ret(lua, LuaValue::Nil);
    };
    if !with_world(lua, |w| w.is_client) {
        let method = if play { "Play" } else { "Stop" };
        return Err(ScriptError(format!(
            "AudioPlayer:{method}(atTime) cannot be used on the server"
        )));
    }
    let id = with_world(lua, |w| {
        w.audio.next_action += 1;
        let id = w.audio.next_action;
        w.audio.scheduled.push(Scheduled {
            id,
            player: this,
            play,
            at,
        });
        id
    });
    Outcome::ret(lua, id)
}

pub(super) fn audio_play(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    play_or_stop(lua, this, a, true)
}

pub(super) fn audio_stop(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    play_or_stop(lua, this, a, false)
}

/// Cancels a scheduled `Play` or `Stop`: true if it was still waiting.
pub(super) fn audio_cancel(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = a.opt_number(0)?.map(|n| n as i64);
    let canceled = with_world(lua, |w| {
        let before = w.audio.scheduled.len();
        w.audio.scheduled.retain(|s| Some(s.id) != id);
        w.audio.scheduled.len() != before
    });
    Outcome::ret(lua, canceled)
}

/// `SoundService:GetMixerTime`: seconds on the clock scheduled `Play` and
/// `Stop` use. Rook's is the DataModel's own clock (Inference: Studio's
/// starts from an arbitrary value).
pub(super) fn get_mixer_time(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, with_world(lua, |w| w.scheduler.now()))
}

fn class_pins(lua: &Lua, this: InstanceId) -> (&'static [&'static str], &'static [&'static str]) {
    with_world(lua, |w| audio_api::pins(w.dom.class_name(this))).unwrap_or((&[], &[]))
}

pub(super) fn get_input_pins(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(
        lua,
        lua.create_sequence_from(class_pins(lua, this).0.iter().copied())?,
    )
}

pub(super) fn get_output_pins(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(
        lua,
        lua.create_sequence_from(class_pins(lua, this).1.iter().copied())?,
    )
}

/// The connected Wires on one of this instance's pins.
pub(super) fn get_connected_wires(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pin = a.string(0)?;
    let wires = with_world(lua, |w| {
        let dom = &w.dom;
        let name = |wire, p| dom.string_property(wire, p).unwrap_or_default();
        audio_api::connections(dom, &audio_api::all_wires(w))
            .into_iter()
            .filter(|c| {
                (c.from == this && name(c.wire, "SourceName") == pin)
                    || (c.to == this && name(c.wire, "TargetName") == pin)
            })
            .map(|c| c.wire)
            .collect::<Vec<_>>()
    });
    ret_instances(lua, &wires)
}

/// The curve property a `Set...`/`Get...Attenuation` method works on.
fn curve_property(method: &str) -> &'static str {
    if method.contains("Angle") {
        "AngleAttenuation"
    } else {
        "DistanceAttenuation"
    }
}

/// `SetDistanceAttenuation(curve)` and `SetAngleAttenuation(curve)`: a
/// table of distance (or angle) to volume; empty or nil for the default.
/// A key that isn't a number is an error (observed message).
fn set_curve(lua: &Lua, this: InstanceId, a: &Args, method: &str) -> ApiResult<Outcome> {
    let class = with_world(lua, |w| w.dom.class_name(this).to_owned());
    let mut points = Vec::new();
    if let LuaValue::Table(t) = a.get(0) {
        for pair in t.clone().pairs::<LuaValue, LuaValue>() {
            let (k, v) = pair?;
            let key = crate::runtime::ctx::args::number_of(&k)
                .ok_or_else(|| ScriptError(format!("{class}:{method}: numeric key expected.")))?;
            let value = crate::runtime::ctx::args::number_of(&v)
                .ok_or_else(|| ScriptError(format!("{class}:{method}: numeric value expected.")))?;
            points.push((key as f32, value as f32));
        }
    }
    let property = curve_property(method);
    mutate(lua, |w| {
        audio_api::write_curve(&mut w.dom, this, property, points)
    })?;
    Outcome::ret(lua, ())
}

fn get_curve(lua: &Lua, this: InstanceId, method: &str) -> ApiResult<Outcome> {
    let points = with_world(lua, |w| {
        audio_api::read_curve(&w.dom, this, curve_property(method))
    });
    let t: Table = lua.create_table()?;
    for (k, v) in points {
        t.raw_set(f64::from(k), f64::from(v))?;
    }
    Outcome::ret(lua, t)
}

pub(super) fn set_distance_attenuation(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    set_curve(lua, this, a, "SetDistanceAttenuation")
}

pub(super) fn set_angle_attenuation(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    set_curve(lua, this, a, "SetAngleAttenuation")
}

pub(super) fn get_distance_attenuation(
    lua: &Lua,
    this: InstanceId,
    _: &Args,
) -> ApiResult<Outcome> {
    get_curve(lua, this, "GetDistanceAttenuation")
}

pub(super) fn get_angle_attenuation(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    get_curve(lua, this, "GetAngleAttenuation")
}

/// `AudioEmitter:GetAudibilityFor(listener)` and
/// `AudioListener:GetAudibilityFor(emitter)`.
pub(super) fn get_audibility_for(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    // Nil is heard at 0, as an unconnected one is (measured).
    let Some(other) = a.object(0)? else {
        return Outcome::ret(lua, 0.0);
    };
    let level = with_world(lua, |w| {
        if w.dom.is_a(this, "AudioEmitter") {
            audio_api::audibility(w, this, other)
        } else {
            audio_api::audibility(w, other, this)
        }
    });
    Outcome::ret(lua, f64::from(level))
}

pub(super) fn get_interacting_listeners(
    lua: &Lua,
    this: InstanceId,
    _: &Args,
) -> ApiResult<Outcome> {
    let ids = with_world(lua, |w| {
        audio_api::interacting_with(w, this, "AudioListener")
    });
    ret_instances(lua, &ids)
}

pub(super) fn get_interacting_emitters(
    lua: &Lua,
    this: InstanceId,
    _: &Args,
) -> ApiResult<Outcome> {
    let ids = with_world(lua, |w| {
        audio_api::interacting_with(w, this, "AudioEmitter")
    });
    ret_instances(lua, &ids)
}

/// `AudioAnalyzer:GetSpectrum`: the engine's last measurement on a client;
/// empty on a server (creator-docs) or before anything was measured.
pub(super) fn get_spectrum(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let bins = with_world(lua, |w| w.audio.spectra.get(&this).cloned()).unwrap_or_default();
    Outcome::ret(
        lua,
        lua.create_sequence_from(bins.into_iter().map(f64::from))?,
    )
}

/// The most waveform samples one call returns, so a script can't ask for
/// a table that exhausts memory (Inference: Studio's limit isn't
/// documented).
const MAX_WAVEFORM_SAMPLES: usize = 1_000_000;

/// `AudioPlayer:GetWaveformAsync(timeRange, samples)` and
/// `AudioTextToSpeech:GetWaveformAsync(timeRange, samples)`: `samples`
/// values in -1 to 1 from the loaded asset's waveform over `timeRange`, or
/// an empty table when it isn't loaded or the range misses it
/// (creator-docs; `docs/behavior/audio/audio-api.md`). The waveform is
/// read at once from the engine's loaded audio; text-to-speech audio is
/// never generated in Rook, so its table is always empty.
pub(super) fn get_waveform(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let range = a
        .userdata::<crate::types::LNumberRange>(0, "NumberRange")?
        .0;
    let samples = a.number(1)?;
    let values = if !samples.is_finite() || samples <= 0.0 {
        Vec::new()
    } else {
        let count = (samples as usize).min(MAX_WAVEFORM_SAMPLES);
        with_world(lua, |w| {
            w.audio
                .waveforms
                .get(&this)
                .map(|audio| audio.waveform(f64::from(range.min), f64::from(range.max), count))
        })
        .unwrap_or_default()
    };
    Outcome::ret(
        lua,
        lua.create_sequence_from(values.into_iter().map(f64::from))?,
    )
}

/// `AudioTextToSpeech:LoadAsync`: generating speech needs Roblox's
/// service, which Rook has no part of, so generation cannot complete and
/// this returns `Enum.AssetFetchStatus.Failure` (creator-docs: Failure
/// when generation could not be completed). Nothing is synthesized and no
/// remote service is used.
pub(super) fn tts_load(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let status = crate::types::enums::named_item(lua, "AssetFetchStatus", "Failure")?;
    Outcome::ret(lua, status)
}

/// `AudioTextToSpeech:Play`: plays generated speech from `TimePosition`.
/// Rook generates none, so only an instance whose `IsLoaded` is true
/// becomes `IsPlaying`; otherwise nothing changes.
pub(super) fn tts_play(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        if w.dom.bool_property(this, "IsLoaded") == Some(true) {
            w.dom
                .set_property_by_name(this, "IsPlaying", rook_types::Value::Bool(true))?;
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

/// `AudioTextToSpeech:Pause`: stops where `TimePosition` is.
pub(super) fn tts_pause(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, "IsPlaying", rook_types::Value::Bool(false))
    })?;
    Outcome::ret(lua, ())
}

/// `AudioTextToSpeech:Unload`: frees the generated speech, if any.
pub(super) fn tts_unload(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, "IsPlaying", rook_types::Value::Bool(false))?;
        w.dom
            .set_property_by_name(this, "IsLoaded", rook_types::Value::Bool(false))
    })?;
    Outcome::ret(lua, ())
}

/// `VideoPlayer:LoadAsync`: fetching and decoding video needs a media
/// pipeline, which Rook has no part of, so the content cannot load and
/// this returns `Enum.AssetFetchStatus.Failure` (creator-docs: a failure
/// status when the content could not be fetched). Nothing is fetched or
/// decoded and `IsLoaded` stays false.
pub(super) fn video_load(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let status = crate::types::enums::named_item(lua, "AssetFetchStatus", "Failure")?;
    Outcome::ret(lua, status)
}

/// `VideoPlayer:Play`: plays from `TimePosition`. Rook decodes no video,
/// so only a loaded player (which Rook never makes) starts playing;
/// otherwise nothing changes and `IsPlaying` stays false.
pub(super) fn video_play(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        if w.dom.bool_property(this, "IsLoaded") == Some(true) {
            w.dom
                .set_property_by_name(this, "IsPlaying", rook_types::Value::Bool(true))?;
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

/// `VideoPlayer:Pause`: stops where `TimePosition` is.
pub(super) fn video_pause(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, "IsPlaying", rook_types::Value::Bool(false))
    })?;
    Outcome::ret(lua, ())
}

/// `VideoPlayer:Unload`: frees the content: `IsLoaded` and `IsPlaying`
/// become false and `TimePosition` resets to 0 (creator-docs).
pub(super) fn video_unload(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, "IsPlaying", rook_types::Value::Bool(false))?;
        w.dom
            .set_property_by_name(this, "IsLoaded", rook_types::Value::Bool(false))?;
        w.dom
            .set_property_by_name(this, "TimePosition", rook_types::Value::Float64(0.0))
    })?;
    Outcome::ret(lua, ())
}

/// `AudioFilter:GetGainAt(frequency)`: the gain in decibels of the
/// filter's frequency response at `frequency` Hz (creator-docs;
/// `AudioFilter`, `docs/behavior/audio/audio-api.md`). `Bypass` is a
/// playback toggle and doesn't change the curve; the properties stay at
/// their defaults if an instance lacks them (Inference).
pub(super) fn get_gain_at(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let frequency = a.number(0)?;
    let (curve, cutoff, gain, q) = with_world(lua, |w| {
        let dom = &w.dom;
        let curve = dom
            .enum_item_property(this, "FilterType")
            .and_then(rook_audio::filter::Curve::from_name)
            .unwrap_or(rook_audio::filter::Curve::Peak);
        let cutoff = dom.number_property(this, "Frequency").unwrap_or(2000.0);
        let gain = dom.number_property(this, "Gain").unwrap_or(0.0);
        let q = dom.number_property(this, "Q").unwrap_or(0.707);
        (curve, cutoff, gain, q)
    });
    Outcome::ret(
        lua,
        rook_audio::filter::gain_db(curve, frequency, cutoff, gain, q),
    )
}

/// `AudioDeviceInput:GetUserIdAccessList()`: the stored user IDs, in list
/// order (`docs/behavior/audio/audio-api.md`).
pub(super) fn get_user_id_access_list(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let ids = with_world(lua, |w| audio_api::read_access_list(&w.dom, this));
    Outcome::ret(lua, lua.create_sequence_from(ids)?)
}

/// `AudioDeviceInput:SetUserIdAccessList(userIds)`: stores a list of user
/// IDs. A missing or non-table argument raises an argument error, and an
/// entry that isn't a non-negative whole number raises the list error
/// (Inference: Studio's exact messages aren't measured).
pub(super) fn set_user_id_access_list(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let ids = match a.get(0) {
        LuaValue::Nil => return Err(a.missing(0)),
        LuaValue::Table(t) => {
            let mut ids = Vec::new();
            for item in t.clone().sequence_values::<LuaValue>() {
                let item = item?;
                let Some(n) = crate::runtime::ctx::args::number_of(&item) else {
                    return Err(ScriptError(
                        "SetUserIdAccessList expects an array of user IDs".into(),
                    ));
                };
                if !n.is_finite() || n.fract() != 0.0 || n < 0.0 || n > i64::MAX as f64 {
                    return Err(ScriptError(
                        "SetUserIdAccessList expects an array of user IDs".into(),
                    ));
                }
                ids.push(n as i64);
            }
            ids
        }
        _ => return Err(a.wrong(0, "table")),
    };
    mutate(lua, |w| {
        audio_api::write_access_list(&mut w.dom, this, &ids)
    })?;
    Outcome::ret(lua, ())
}

pub(super) fn recorder_can_record(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, false)
}

pub(super) fn recorder_record(_: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Err(ScriptError(
        "AudioRecorder:RecordAsync cannot record audio in Rook".into(),
    ))
}

pub(super) fn recorder_stop(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, ())
}

pub(super) fn recorder_clear(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, ())
}

pub(super) fn recorder_temporary_content(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(
        lua,
        crate::types::content::LContent(rook_types::Content::none()),
    )
}

pub(super) fn recorder_unrecordable(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let ids = with_world(lua, |w| audio_api::unrecordable_upstream(&w.dom, this));
    ret_instances(lua, &ids)
}

/// Fire each wirable instance's `WiringChanged(connected, pin, wire,
/// other)` for a connection or disconnection the journal just caused.
pub(crate) fn fire_wiring_changed(lua: &Lua, events: Vec<audio_api::WiringEvent>) {
    for event in events {
        let Ok(pin) = lua.create_string(&event.pin) else {
            continue;
        };
        let (Ok(wire), Ok(other)) = (
            crate::api::instance::push_instance(lua, event.wire),
            crate::api::instance::push_instance(lua, event.other),
        ) else {
            continue;
        };
        let args = [
            LuaValue::Boolean(event.connected),
            LuaValue::String(pin),
            LuaValue::UserData(wire),
            LuaValue::UserData(other),
        ];
        crate::runtime::threads::fire(
            lua,
            &crate::runtime::signal::SignalKey::event(event.instance, "WiringChanged"),
            &args,
        );
    }
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("SoundService", "GetMixerTime") => get_mixer_time,
        ("AudioPlayer", "Play") => audio_play,
        ("AudioPlayer", "Stop") => audio_stop,
        ("AudioPlayer", "Cancel") => audio_cancel,
        ("AudioPlayer" | "AudioTextToSpeech", "GetWaveformAsync") => get_waveform,
        ("AudioTextToSpeech", "LoadAsync") => tts_load,
        ("AudioTextToSpeech", "Play") => tts_play,
        ("AudioTextToSpeech", "Pause") => tts_pause,
        ("AudioTextToSpeech", "Unload") => tts_unload,
        ("VideoPlayer", "LoadAsync") => video_load,
        ("VideoPlayer", "Play") => video_play,
        ("VideoPlayer", "Pause") => video_pause,
        ("VideoPlayer", "Unload") => video_unload,
        ("AudioFilter", "GetGainAt") => get_gain_at,
        ("AudioDeviceInput", "GetUserIdAccessList") => get_user_id_access_list,
        ("AudioDeviceInput", "SetUserIdAccessList") => set_user_id_access_list,
        ("AudioRecorder", "CanRecordAsync") => recorder_can_record,
        ("AudioRecorder", "RecordAsync") => recorder_record,
        ("AudioRecorder", "Stop") => recorder_stop,
        ("AudioRecorder", "Clear") => recorder_clear,
        ("AudioRecorder", "GetTemporaryContent") => recorder_temporary_content,
        ("AudioRecorder", "GetUnrecordableInstancesAsync") => recorder_unrecordable,
        (c, "GetInputPins") if crate::audio_api::pins(c).is_some() => get_input_pins,
        (c, "GetOutputPins") if crate::audio_api::pins(c).is_some() => get_output_pins,
        (c, "GetConnectedWires") if crate::audio_api::pins(c).is_some() => get_connected_wires,
        ("AudioEmitter" | "AudioListener", "SetDistanceAttenuation") => set_distance_attenuation,
        ("AudioEmitter" | "AudioListener", "GetDistanceAttenuation") => get_distance_attenuation,
        ("AudioEmitter" | "AudioListener", "SetAngleAttenuation") => set_angle_attenuation,
        ("AudioEmitter" | "AudioListener", "GetAngleAttenuation") => get_angle_attenuation,
        ("AudioEmitter" | "AudioListener", "GetAudibilityFor") => get_audibility_for,
        ("AudioEmitter", "GetInteractingListeners") => get_interacting_listeners,
        ("AudioListener", "GetInteractingEmitters") => get_interacting_emitters,
        ("AudioAnalyzer", "GetSpectrum") => get_spectrum,
        _ => return None,
    })
}
