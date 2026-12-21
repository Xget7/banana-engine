//! The audio API's rules that scripts and the engine share: which pins
//! each class has, which Wires are connected, where emitters and
//! listeners are, how audible one is to the other, and the ranges its
//! properties keep to (`docs/behavior/audio/audio-api.md`; all observed in
//! Studio 0.742 unless marked).
//!
//! The engine builds the graph it hears from these; scripts read
//! `Wire.Connected` and call `GetAudibilityFor` through the same
//! functions.

mod access;
mod curves;
mod ranges;
mod wiring;

pub use access::{read_access_list, write_access_list};
pub use curves::{read_curve, write_curve};
pub(crate) use ranges::clamp;
pub use wiring::{
    Wiring, WiringEvent, reset_wiring, take_wiring_changes, touches_wiring, wiring_changes,
    wiring_from, wiring_now,
};

use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;

use rook_dom::{Change, Dom, InstanceId};
use rook_types::{CFrame, RollOffMode, Value};

use crate::runtime::world::World;

/// The pins of a class Rook wires: its inputs (what a Wire's
/// `TargetName` may name) and outputs (`SourceName`), as Studio's
/// `GetInputPins` and `GetOutputPins` list them.
pub fn pins(class: &str) -> Option<(&'static [&'static str], &'static [&'static str])> {
    const IN: &[&str] = &["Input"];
    const OUT: &[&str] = &["Output"];
    const NONE: &[&str] = &[];
    Some(match class {
        // AudioTextToSpeech: creator-docs, one Output pin and no input pin.
        // VideoPlayer: Studio 0.751 Edit, GetInputPins is empty and
        // GetOutputPins is Output.
        // AudioWindSynthesizer: Inference, it has no input properties and
        // its pinned declaration lists only the wiring methods.
        "AudioPlayer"
        | "AudioListener"
        | "AudioDeviceInput"
        | "AudioTextToSpeech"
        | "VideoPlayer"
        | "AudioWindSynthesizer" => (NONE, OUT),
        "AudioEmitter" | "AudioDeviceOutput" | "AudioAnalyzer" | "AudioSpeechToText"
        | "AudioRecorder" | "VideoDisplay" => (IN, NONE),
        "AudioCompressor" => (&["Input", "Sidechain"], OUT),
        // Measured in Studio 0.748 (GetInputPins / GetOutputPins).
        "AudioChannelMixer" => (
            &[
                "BackLeft",
                "BackRight",
                "Center",
                "Input",
                "Left",
                "Right",
                "Sub",
                "SurroundLeft",
                "SurroundRight",
                "TopBackLeft",
                "TopBackRight",
                "TopLeft",
                "TopRight",
            ],
            OUT,
        ),
        "AudioChannelSplitter" => (
            IN,
            &[
                "BackLeft",
                "BackRight",
                "Center",
                "Left",
                "Output",
                "Right",
                "Sub",
                "SurroundLeft",
                "SurroundRight",
                "TopBackLeft",
                "TopBackRight",
                "TopLeft",
                "TopRight",
            ],
        ),
        c if is_effect(c) => (IN, OUT),
        _ => return None,
    })
}

/// The effect classes: one input, one output, and `Bypass`.
pub fn is_effect(class: &str) -> bool {
    matches!(
        class,
        "AudioFader"
            | "AudioEqualizer"
            | "AudioReverb"
            | "AudioDistortion"
            | "AudioPitchShifter"
            | "AudioEcho"
            | "AudioChorus"
            | "AudioCompressor"
            | "AudioFilter"
            | "AudioFlanger"
            | "AudioTremolo"
            | "AudioLimiter"
            | "AudioGate"
    )
}

/// Whether instances of `class` take part in the graph (as a node or a
/// Wire).
pub fn in_graph(class: &str) -> bool {
    class == "Wire" || pins(class).is_some()
}

/// The audio API's instances and Wires in the DataModel, brought up to
/// date from the journal whenever asked, so neither a script's
/// `Wire.Connected` nor the mixer looks through the whole tree.
#[derive(Debug, Default)]
pub struct GraphNodes {
    cursor: u64,
    scanned: bool,
    /// In id order, the order the graph is built in.
    ids: BTreeSet<InstanceId>,
}

impl GraphNodes {
    /// Catch up with the journal: called when asked, and before the
    /// journal is trimmed at the end of a frame.
    pub fn note_changes(&mut self, dom: &Dom) {
        if !std::mem::replace(&mut self.scanned, true) {
            let all = dom.descendants(dom.root());
            self.ids
                .extend(all.into_iter().filter(|&i| in_graph(dom.class_name(i))));
        }
        let changes = dom.journal().since(self.cursor);
        rook_types::count!(JournalReadAudio, changes.len());
        for change in changes {
            match change {
                Change::Reparented { subtree, .. } => {
                    for &i in subtree.iter().filter(|&&i| in_graph(dom.class_name(i))) {
                        if dom.is_ancestor_of(dom.root(), i) {
                            self.ids.insert(i);
                        } else {
                            self.ids.remove(&i);
                        }
                    }
                }
                Change::Collected(id) => _ = self.ids.remove(id),
                _ => {}
            }
        }
        self.cursor = dom.journal().end();
    }

    /// Whether the DataModel holds no node or Wire at all.
    pub fn is_empty(&mut self, dom: &Dom) -> bool {
        self.note_changes(dom);
        self.ids.is_empty()
    }

    /// Every node and Wire, in id order.
    pub fn all(&mut self, dom: &Dom) -> Vec<InstanceId> {
        self.note_changes(dom);
        self.ids.iter().copied().collect()
    }

    /// Those of `class`, in id order.
    pub fn of_class(&mut self, dom: &Dom, class: &str) -> Vec<InstanceId> {
        self.note_changes(dom);
        (self.ids.iter().copied())
            .filter(|&i| dom.class_name(i) == class)
            .collect()
    }
}

/// Play or stop an AudioPlayer where its `TimePosition` is. Playing one
/// that plays already changes nothing.
pub fn set_playing(w: &mut World, id: InstanceId, play: bool) -> Result<(), rook_dom::DomError> {
    let playing = w.dom.bool_property(id, "IsPlaying") == Some(true);
    if play && !playing {
        w.sounds.entry(id).or_default().loops = 0;
    }
    w.dom
        .set_property_by_name(id, "IsPlaying", Value::Bool(play))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Connection {
    pub wire: InstanceId,
    pub from: InstanceId,
    pub to: InstanceId,
    /// The target pin is a compressor's **Sidechain**.
    pub sidechain: bool,
    /// The source pin is one of a splitter's channels.
    pub from_channel: Option<rook_audio::graph::Channel>,
    /// The target pin is one of a mixer's channels.
    pub to_channel: Option<rook_audio::graph::Channel>,
}

fn in_tree(dom: &Dom, id: InstanceId) -> bool {
    dom.get(id).is_some() && dom.is_ancestor_of(dom.root(), id)
}

/// What `wire` would connect, before loops are looked at: both ends set,
/// the wire and both ends in the DataModel, pins that exist on the ends
/// (names are case-sensitive), and not an instance to itself.
fn ends(dom: &Dom, wire: InstanceId) -> Option<Connection> {
    if !in_tree(dom, wire) {
        return None;
    }
    let from = dom.ref_property(wire, "SourceInstance")?;
    let to = dom.ref_property(wire, "TargetInstance")?;
    if from == to || !in_tree(dom, from) || !in_tree(dom, to) {
        return None;
    }
    let source = dom.string_property(wire, "SourceName").unwrap_or_default();
    let target = dom.string_property(wire, "TargetName").unwrap_or_default();
    let (_, outputs) = pins(dom.class_name(from))?;
    let (inputs, _) = pins(dom.class_name(to))?;
    (outputs.contains(&source.as_str()) && inputs.contains(&target.as_str())).then(|| Connection {
        wire,
        from,
        to,
        sidechain: target == "Sidechain",
        from_channel: rook_audio::graph::Channel::of_pin(&source),
        to_channel: rook_audio::graph::Channel::of_pin(&target),
    })
}

/// The connected wires among `wires`. A wire that would close a loop isn't
/// connected; of the wires in a loop, the ones made first are kept
/// (observed for two: the second wire to close the loop read false;
/// Inference for more, by instance order).
pub fn connections(dom: &Dom, wires: &[InstanceId]) -> Vec<Connection> {
    let mut sorted = wires.to_vec();
    sorted.sort();
    let mut next: FxHashMap<InstanceId, Vec<InstanceId>> = FxHashMap::default();
    let mut out = Vec::new();
    for wire in sorted {
        let Some(c) = ends(dom, wire) else {
            continue;
        };
        if reaches(&next, c.to, c.from) {
            continue;
        }
        next.entry(c.from).or_default().push(c.to);
        out.push(c);
    }
    out
}

fn reaches(
    next: &FxHashMap<InstanceId, Vec<InstanceId>>,
    from: InstanceId,
    to: InstanceId,
) -> bool {
    let mut stack = vec![from];
    let mut seen = FxHashSet::default();
    while let Some(n) = stack.pop() {
        if n == to {
            return true;
        }
        if seen.insert(n) {
            stack.extend(next.get(&n).into_iter().flatten().copied());
        }
    }
    false
}

pub(crate) fn all_wires(w: &World) -> Vec<InstanceId> {
    w.audio.graph.borrow_mut().of_class(&w.dom, "Wire")
}

/// Where an emitter or listener is: its parent's world CFrame, for a
/// BasePart, Attachment, Camera or Model (its pivot). Under anything else
/// it is nowhere: an emitter isn't heard and a listener hears nothing
/// (creator-docs; Confirmed for a Folder, and for a Model through its
/// pivot). Unlike a Sound it needn't be in Workspace (a part in
/// ReplicatedStorage worked). `PositionType` Instance changed nothing in
/// Studio 0.742, so `PositionInstance` is ignored.
pub fn place(w: &World, id: InstanceId) -> Option<CFrame> {
    let dom = &w.dom;
    let parent = dom.parent(id)?;
    let cframe = |i| dom.cframe_property(i, "CFrame");
    if dom.is_a(parent, "Attachment") {
        let part = dom
            .parent(parent)
            .and_then(cframe)
            .unwrap_or(CFrame::IDENTITY);
        return Some(part * cframe(parent)?);
    }
    if dom.is_a(parent, "BasePart") || dom.is_a(parent, "Camera") {
        return cframe(parent);
    }
    if dom.is_a(parent, "Model") {
        return Some(crate::api::pivot_of(w, parent));
    }
    None
}

/// What of an emitter or listener decides how it hears or is heard, read
/// once: the engine keeps these between frames, and only where the two
/// are changes each frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Hearer {
    /// `AudioInteractionGroup`.
    group: String,
    /// An emitter's `DistanceAttenuationMode` (`None` for Custom).
    mode: Option<RollOffMode>,
    /// An emitter's `DistanceAttenuationBounds`.
    bounds: [f32; 2],
    distance: Vec<(f32, f32)>,
    angle: Vec<(f32, f32)>,
}

impl Hearer {
    pub fn read(dom: &Dom, id: InstanceId) -> Self {
        let mode = match dom.enum_item_property(id, "DistanceAttenuationMode") {
            Some("InverseTapered") => Some(RollOffMode::InverseTapered),
            Some("Linear") => Some(RollOffMode::Linear),
            Some("LinearSquared") => Some(RollOffMode::LinearSquare),
            Some("Inverse") => Some(RollOffMode::Inverse),
            _ => None,
        };
        Self {
            group: (dom.str_property(id, "AudioInteractionGroup"))
                .map_or_else(String::new, std::borrow::Cow::into_owned),
            mode,
            bounds: dom
                .number_range_property(id, "DistanceAttenuationBounds")
                .map_or([4.0, 10_000.0], |r| [r.min, r.max]),
            distance: read_curve(dom, id, "DistanceAttenuation"),
            angle: read_curve(dom, id, "AngleAttenuation"),
        }
    }

    /// Whether this listener can hear `emitter` at all: the same
    /// `AudioInteractionGroup` (an emitter in group "x" was silent to a
    /// listener in "").
    pub fn interacts(&self, emitter: &Hearer) -> bool {
        self.group == emitter.group
    }

    /// How loud this listener, at `l`, hears `emitter`, at `e`, 0 to 1:
    /// the emitter's distance attenuation times the listener's curve,
    /// times both angle curves (`GetAudibilityFor`, Confirmed for
    /// distance; angles by creator-docs).
    pub fn audibility(&self, l: CFrame, emitter: &Hearer, e: CFrame) -> f32 {
        if !self.interacts(emitter) {
            return 0.0;
        }
        let offset = l.position - e.position;
        let distance = offset.length();
        let by_distance = rook_audio::spatial::emitter_attenuation(
            emitter.mode,
            emitter.bounds,
            &emitter.distance,
            distance,
        ) * rook_audio::spatial::curve(&self.distance, distance);
        // The angle between each one's look vector and the other (Inference
        // for the listener's: the docs give only the emitter's).
        let angle = |c: CFrame, to: glam::Vec3| {
            let look = c.rotation * glam::Vec3::NEG_Z;
            if to.length() < 1e-6 {
                0.0
            } else {
                look.angle_between(to).to_degrees()
            }
        };
        let by_angle = rook_audio::spatial::curve(&emitter.angle, angle(e, offset))
            * rook_audio::spatial::curve(&self.angle, angle(l, -offset));
        by_distance * by_angle
    }

    /// The left and right gains this listener, at `l`, hears `emitter`, at
    /// `e`, at: its audibility, panned by direction from the listener as a
    /// Sound is (Inference: Studio's listener output, split to stereo, gave
    /// the same levels as a Sound's at 30 and 60 degrees; nearer than about
    /// 8 studs Studio also spreads a sound over more speakers, which Rook
    /// doesn't, Approximation).
    pub fn heard(&self, l: CFrame, emitter: &Hearer, e: CFrame) -> Option<[f32; 2]> {
        let level = self.audibility(l, emitter, e);
        if level <= 0.0 {
            return None;
        }
        let local = l.rotation.transpose() * (e.position - l.position);
        Some(rook_audio::spatial::pan(local).map(|g| g * level))
    }
}

/// Whether `listener` can hear `emitter` at all ([`Hearer::interacts`]).
pub fn interacting(dom: &Dom, emitter: InstanceId, listener: InstanceId) -> bool {
    let group = |id| {
        dom.str_property(id, "AudioInteractionGroup")
            .unwrap_or_default()
    };
    group(emitter) == group(listener)
}

/// How loud `listener` hears `emitter`, 0 to 1 ([`Hearer::audibility`]).
/// Studio updates the answer at its audio rate, so a read straight after
/// a move gives the old one; Rook's is always current (Approximation).
pub fn audibility(w: &World, emitter: InstanceId, listener: InstanceId) -> f32 {
    let dom = &w.dom;
    if !interacting(dom, emitter, listener) {
        return 0.0;
    }
    let (Some(e), Some(l)) = (place(w, emitter), place(w, listener)) else {
        return 0.0;
    };
    Hearer::read(dom, listener).audibility(l, &Hearer::read(dom, emitter), e)
}

/// The emitters (or listeners) in the DataModel that `id` can interact
/// with: those of the other kind in its `AudioInteractionGroup`.
pub(crate) fn interacting_with(w: &World, id: InstanceId, class: &str) -> Vec<InstanceId> {
    let dom = &w.dom;
    let mut found = w.audio.graph.borrow_mut().of_class(dom, class);
    found.retain(|&i| interacting(dom, i, id));
    found
}

pub fn unrecordable_upstream(dom: &Dom, recorder: InstanceId) -> Vec<InstanceId> {
    let wires: Vec<InstanceId> = dom
        .descendants(dom.root())
        .into_iter()
        .filter(|&id| dom.class_name(id) == "Wire")
        .collect();
    let connections = connections(dom, &wires);
    let mut visited = FxHashSet::default();
    visited.insert(recorder);
    let mut stack = vec![recorder];
    let mut found = BTreeSet::new();
    while let Some(node) = stack.pop() {
        for connection in connections.iter().filter(|c| c.to == node) {
            if !visited.insert(connection.from) {
                continue;
            }
            if dom.class_name(connection.from) == "AudioDeviceInput" {
                found.insert(connection.from);
            }
            stack.push(connection.from);
        }
    }
    found.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(
        dom: &mut Dom,
        from: InstanceId,
        to: InstanceId,
        source: &str,
        target: &str,
    ) -> InstanceId {
        let id = dom.create_by_name("Wire").unwrap();
        dom.set_parent(id, Some(dom.root())).unwrap();
        dom.set_property_by_name(id, "SourceInstance", Value::Ref(Some(from.to_ref())))
            .unwrap();
        dom.set_property_by_name(id, "TargetInstance", Value::Ref(Some(to.to_ref())))
            .unwrap();
        dom.set_property_by_name(id, "SourceName", Value::String(source.into()))
            .unwrap();
        dom.set_property_by_name(id, "TargetName", Value::String(target.into()))
            .unwrap();
        id
    }

    #[test]
    fn audio_recorder_pins_and_unrecordable_traversal() {
        assert_eq!(pins("AudioRecorder"), Some((&["Input"][..], &[][..])));
        assert!(in_graph("AudioRecorder"));
        let mut dom = Dom::new();
        let root = dom.root();
        let mut make = |class| {
            let id = dom.create_by_name(class).unwrap();
            dom.set_parent(id, Some(root)).unwrap();
            id
        };
        let recorder = make("AudioRecorder");
        let other = make("AudioRecorder");
        let mic = make("AudioDeviceInput");
        let other_mic = make("AudioDeviceInput");
        let effect = make("AudioFader");
        let into_effect = wire(&mut dom, mic, effect, "Output", "Input");
        let into_recorder = wire(&mut dom, effect, recorder, "Output", "Input");
        let direct = wire(&mut dom, mic, recorder, "Output", "Input");
        let other_wire = wire(&mut dom, other_mic, other, "Output", "Input");
        assert_eq!(unrecordable_upstream(&dom, recorder), vec![mic]);
        assert_eq!(unrecordable_upstream(&dom, other), vec![other_mic]);
        dom.set_property_by_name(direct, "TargetName", Value::String("Missing".into()))
            .unwrap();
        assert_eq!(unrecordable_upstream(&dom, recorder), vec![mic]);
        dom.set_property_by_name(into_recorder, "TargetName", Value::String("Missing".into()))
            .unwrap();
        assert!(unrecordable_upstream(&dom, recorder).is_empty());
        dom.set_property_by_name(into_recorder, "TargetName", Value::String("Input".into()))
            .unwrap();
        assert_eq!(unrecordable_upstream(&dom, recorder), vec![mic]);
        dom.set_property_by_name(into_effect, "TargetInstance", Value::Ref(None))
            .unwrap();
        assert!(unrecordable_upstream(&dom, recorder).is_empty());
        dom.set_parent(other_wire, None).unwrap();
        assert!(unrecordable_upstream(&dom, other).is_empty());
    }
}
