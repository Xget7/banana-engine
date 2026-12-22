//! One AnimationTrack's playback: where it is in its clip, how fast it
//! goes, its weight fading toward a target, and what it reaches as it
//! moves (docs/behavior/characters/animation.md#tracks).
//!
//! [`Track::advance`] returns the events to fire.

use std::collections::BTreeMap;

use mlua::Value as LuaValue;
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use super::ClipKey;
use super::clip::Clip;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum ParameterKey {
    Name(String),
    Table,
    Function,
    Thread,
    Components([u32; 3]),
    Frame([u32; 12]),
    BufferLength(usize),
    UserData,
    Other,
}

impl From<&str> for ParameterKey {
    fn from(value: &str) -> Self {
        Self::Name(value.to_owned())
    }
}

impl From<String> for ParameterKey {
    fn from(value: String) -> Self {
        Self::Name(value)
    }
}

/// Confirmed: the API dump's default `fadeTime` of `Play`, `Stop` and
/// `AdjustWeight` (0.100000001, a float's 0.1).
pub(crate) const DEFAULT_FADE: f64 = 0.1;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Event {
    KeyframeReached(String),
    Marker {
        name: String,
        value: String,
    },
    DidLoop,
    /// A track that wasn't looped reached its end.
    Stopped,
    /// The weight faded out after stopping: the track moves nothing now.
    Ended,
}

/// A weight going linearly from `from` to `to` over `time` seconds
/// (Inference: linear).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fade {
    from: f64,
    to: f64,
    time: f64,
    elapsed: f64,
}

impl Fade {
    fn now(&self) -> f64 {
        if self.time <= 0.0 || self.elapsed >= self.time {
            return self.to;
        }
        self.from + (self.to - self.from) * (self.elapsed / self.time)
    }

    fn done(&self) -> bool {
        self.time <= 0.0 || self.elapsed >= self.time
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Track {
    pub(crate) animator: InstanceId,
    /// The Animation it was loaded from (`AnimationTrack.Animation`).
    pub(crate) animation: InstanceId,
    /// The Animation's id when loaded, which `GetTrackByAnimationId` matches.
    pub(crate) animation_id: String,
    pub(crate) clip: Option<ClipKey>,
    /// `Looped` and `Priority` a script set; until then the clip's.
    pub(crate) looped: Option<bool>,
    pub(crate) priority: Option<u32>,
    pub(crate) speed: f64,
    pub(crate) time: f64,
    /// `IsPlaying`: from `Play` until `Stop` or a non-looped end.
    pub(crate) playing: bool,
    /// Moving a joint: playing, or fading out after stopping.
    pub(crate) active: bool,
    pub(crate) moved: bool,
    pub(crate) stepped: bool,
    weight: Fade,
    /// The fade `Play` was given, which an unlooped end fades out over.
    play_fade: f64,
    /// Values a script set with `SetParameter`, read back by
    /// `GetParameter`. Nothing consumes them: Rook reads KeyframeSequences,
    /// never an animation graph (docs/behavior/characters/animation.md#tracks).
    parameters: FxHashMap<ParameterKey, LuaValue>,
    targets: BTreeMap<String, InstanceId>,
}

impl Track {
    pub(crate) fn new(
        animator: InstanceId,
        animation: InstanceId,
        animation_id: String,
        clip: Option<ClipKey>,
    ) -> Self {
        Self {
            animator,
            animation,
            animation_id,
            clip,
            looped: None,
            priority: None,
            speed: 1.0,
            time: 0.0,
            playing: false,
            active: false,
            moved: false,
            stepped: false,
            weight: Fade {
                from: 0.0,
                to: 1.0,
                time: 0.0,
                elapsed: 0.0,
            },
            play_fade: DEFAULT_FADE,
            parameters: FxHashMap::default(),
            targets: BTreeMap::new(),
        }
    }

    /// `WeightCurrent`: 0 unless the track moves something.
    pub(crate) fn weight_current(&self) -> f64 {
        if self.active { self.weight.now() } else { 0.0 }
    }

    pub(crate) fn weight_target(&self) -> f64 {
        self.weight.to
    }

    pub(crate) fn looped(&self, clip: Option<&Clip>) -> bool {
        self.looped.or(clip.map(|c| c.looped)).unwrap_or(false)
    }

    pub(crate) fn priority(&self, clip: Option<&Clip>) -> u32 {
        (self.priority)
            .or(clip.map(|c| c.priority))
            .unwrap_or(super::CORE)
    }

    fn fade_to(&mut self, to: f64, time: f64) {
        let from = self.weight_current();
        self.weight = Fade {
            from,
            to,
            time: time.max(0.0),
            elapsed: 0.0,
        };
    }

    /// `Play(fadeTime, weight, speed)`. A stopped track starts over; one
    /// still playing keeps its place (Inference). Returns whether it
    /// started, which fires `AnimationPlayed`.
    pub(crate) fn play(&mut self, fade: f64, weight: f64, speed: f64) -> bool {
        let started = !self.playing;
        // From the weight it has now: 0 for a track that moved nothing.
        self.fade_to(weight, fade);
        if started {
            if !self.active {
                self.time = 0.0;
                self.moved = false;
            }
            self.playing = true;
            self.active = true;
        }
        self.speed = speed;
        self.play_fade = fade;
        started
    }

    /// `Stop(fadeTime)`: no longer playing; moves on while its weight
    /// fades to 0. Returns whether it was playing, which fires `Stopped`.
    pub(crate) fn stop(&mut self, fade: f64) -> bool {
        let was = self.playing;
        self.playing = false;
        if self.active {
            self.fade_to(0.0, fade);
        }
        was
    }

    pub(crate) fn running(&self) -> bool {
        self.playing || (self.active && self.moved)
    }

    pub(crate) fn adjust_weight(&mut self, weight: f64, fade: f64) {
        self.fade_to(weight, fade);
    }

    pub(crate) fn parameter(&self, key: &ParameterKey) -> Option<&LuaValue> {
        self.parameters.get(key)
    }

    pub(crate) fn set_parameter(&mut self, key: ParameterKey, value: LuaValue) {
        self.parameters.insert(key, value);
    }

    pub(crate) fn target(&self, name: &str) -> Option<InstanceId> {
        self.targets.get(name).copied()
    }

    pub(crate) fn target_names(&self) -> Vec<String> {
        self.targets.keys().cloned().collect()
    }

    pub(crate) fn set_target(&mut self, name: String, target: Option<InstanceId>) {
        match target {
            Some(target) => {
                self.targets.insert(name, target);
            }
            None => {
                self.targets.remove(&name);
            }
        }
    }

    /// Whether a clip's named side of a joint is `part`: a target set for
    /// the name stands in for it, otherwise the name is the part's.
    pub(crate) fn matches_part(&self, name: &str, part: InstanceId, part_name: &str) -> bool {
        match self.targets.get(name) {
            Some(&target) => target == part,
            None => name == part_name,
        }
    }

    /// Set `TimePosition`, kept within the clip (Inference).
    pub(crate) fn seek(&mut self, time: f64, clip: Option<&Clip>) {
        let length = clip.map_or(0.0, |c| c.length);
        self.time = time.clamp(0.0, length);
    }

    /// Move on `dt` seconds of the DataModel's time. A clip still loading
    /// holds the track at its start. Keyframes and markers are reached
    /// when the time passes them going forward, or backward at a negative
    /// speed.
    pub(crate) fn advance(&mut self, dt: f64, clip: Option<&Clip>) -> Vec<Event> {
        let mut events = Vec::new();
        self.stepped = true;
        if !self.active {
            return events;
        }
        self.moved = true;
        self.weight.elapsed += dt;
        if let Some(clip) = clip {
            self.move_time(dt * self.speed, clip, &mut events);
        }
        if !self.playing && self.weight.done() && self.weight.to <= 0.0 {
            self.active = false;
            events.push(Event::Ended);
        }
        events
    }

    fn move_time(&mut self, step: f64, clip: &Clip, events: &mut Vec<Event>) {
        let length = clip.length;
        if step == 0.0 {
            return;
        }
        if length <= 0.0 {
            if self.playing && !self.looped(Some(clip)) {
                self.finish(events);
            }
            return;
        }
        let looped = self.looped(Some(clip));
        let from = self.time;
        let to = from + step;
        if step > 0.0 {
            if to < length || (to == length && !looped) {
                reach(clip, from, to, events);
                self.time = to;
                if to == length && self.playing {
                    self.finish(events);
                }
                return;
            }
            reach(clip, from, length, events);
            if !looped {
                self.time = length;
                if self.playing {
                    self.finish(events);
                }
                return;
            }
            // Each pass over the end is a loop; keyframes at the start
            // are reached again on the way out of it.
            let mut rest = to - length;
            loop {
                events.push(Event::DidLoop);
                if rest < length {
                    reach_from_start(clip, rest, events);
                    self.time = rest;
                    return;
                }
                reach_from_start(clip, length, events);
                rest -= length;
            }
        }
        // Backward: the same, mirrored.
        if to > 0.0 {
            reach_back(clip, to, from, events);
            self.time = to;
            return;
        }
        reach_back(clip, 0.0, from, events);
        if !looped {
            self.time = 0.0;
            if self.playing {
                self.finish(events);
            }
            return;
        }
        let mut rest = -to;
        loop {
            events.push(Event::DidLoop);
            if rest < length {
                reach_back(clip, length - rest, length, events);
                self.time = length - rest;
                return;
            }
            reach_back(clip, 0.0, length, events);
            rest -= length;
        }
    }

    /// A track that isn't looped ends at its last keyframe: `Stopped`
    /// fires and its weight fades out over `Play`'s fade time
    /// (Inference).
    fn finish(&mut self, events: &mut Vec<Event>) {
        self.playing = false;
        let fade = self.play_fade;
        self.fade_to(0.0, fade);
        events.push(Event::Stopped);
    }
}

/// What lies in `(from, to]`.
fn reach(clip: &Clip, from: f64, to: f64, events: &mut Vec<Event>) {
    push_reached(clip, |t| t > from && t <= to, false, events);
}

/// What lies in `[0, to]`: starting over reaches a keyframe at 0.
fn reach_from_start(clip: &Clip, to: f64, events: &mut Vec<Event>) {
    push_reached(clip, |t| t <= to, false, events);
}

/// What lies in `[to, from)`, latest first.
fn reach_back(clip: &Clip, to: f64, from: f64, events: &mut Vec<Event>) {
    push_reached(clip, |t| t >= to && t < from, true, events);
}

/// Named keyframes and markers whose time `within` takes, in the order
/// play meets them; a keyframe's markers come after its name (Inference).
fn push_reached(
    clip: &Clip,
    within: impl Fn(f64) -> bool,
    backward: bool,
    events: &mut Vec<Event>,
) {
    let mut found: Vec<(f64, u8, Event)> = (clip.reached.iter())
        .filter(|k| within(k.time))
        .map(|k| (k.time, 0, Event::KeyframeReached(k.name.clone())))
        .chain((clip.markers.iter()).filter(|m| within(m.time)).map(|m| {
            let event = Event::Marker {
                name: m.name.clone(),
                value: m.value.clone(),
            };
            (m.time, 1, event)
        }))
        .collect();
    found.sort_by(|a, b| {
        let by_time = a.0.total_cmp(&b.0);
        let by_time = if backward { by_time.reverse() } else { by_time };
        by_time.then(a.1.cmp(&b.1))
    });
    events.extend(found.into_iter().map(|(_, _, e)| e));
}
