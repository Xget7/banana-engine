//! A KeyframeSequence read once into what playing it needs: each joint's
//! poses in time order, the named keyframes and the markers
//! (docs/behavior/characters/animation.md#keyframe-sequences).
//!
//! Read from the DOM, so an asset's sequence, one a script built and one
//! `KeyframeSequenceProvider` registered all go through one reader.

use glam::{Quat, Vec3};
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, unit_turn};

use super::CORE;
use super::easing::{Direction, Style, ease};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Turned {
    pub(crate) position: Vec3,
    pub(crate) rotation: Quat,
}

impl Turned {
    pub(crate) const REST: Self = Self {
        position: Vec3::ZERO,
        rotation: Quat::IDENTITY,
    };

    pub(crate) fn packed(cframe: CFrame) -> Self {
        Self {
            position: cframe.position,
            rotation: packed(cframe.unit_quaternion()),
        }
    }

    fn toward(self, goal: Self, alpha: f32) -> Self {
        let near = self.rotation.dot(goal.rotation) > NEARLY_SAME_TURN;
        Self {
            position: self.position.lerp(goal.position, alpha),
            rotation: if near {
                self.rotation * (1.0 - alpha) + goal.rotation * alpha
            } else {
                unit_turn(self.rotation).slerp(unit_turn(goal.rotation), alpha)
            },
        }
    }
}

const NEARLY_SAME_TURN: f32 = 0.9995;
const PACKED_STEPS: f32 = 16383.0;

fn packed(turn: Quat) -> Quat {
    let given = turn.to_array();
    let largest = (1..4).fold(0, |best, i| {
        if given[i].abs() > given[best].abs() {
            i
        } else {
            best
        }
    });
    if !given[largest].is_finite() {
        return Quat::IDENTITY;
    }
    let sign = if given[largest] < 0.0 { -1.0 } else { 1.0 };
    let mut kept = [0.0f32; 4];
    let mut squares = 0.0f32;
    for i in (0..4).filter(|&i| i != largest) {
        let steps = f64::from(given[i] * sign) * std::f64::consts::SQRT_2 * f64::from(PACKED_STEPS);
        kept[i] = steps.trunc() as f32 * std::f32::consts::FRAC_1_SQRT_2 / PACKED_STEPS;
        squares += kept[i] * kept[i];
    }
    kept[largest] = (1.0 - squares).max(0.0).sqrt();
    Quat::from_array(kept)
}

/// One pose of a joint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Key {
    pub(crate) time: f64,
    pub(crate) pose: Turned,
    /// How the segment from this pose to the joint's next one eases.
    pub(crate) style: Style,
    pub(crate) direction: Direction,
}

/// The poses of the joint between the parts named `part0` and `part1`:
/// a Pose's name is its part's, and its parent Pose's name the part the
/// joint holds it to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Curve {
    pub(crate) part0: String,
    pub(crate) part1: String,
    pub(crate) keys: Vec<Key>,
}

/// A Keyframe with a name of its own, which `KeyframeReached` reports.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Named {
    pub(crate) time: f64,
    pub(crate) name: String,
}

/// A KeyframeMarker: its name picks the signal, its value is passed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Marker {
    pub(crate) time: f64,
    pub(crate) name: String,
    pub(crate) value: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Clip {
    /// The last keyframe's time, in seconds.
    pub(crate) length: f64,
    pub(crate) looped: bool,
    /// `Enum.AnimationPriority` value.
    pub(crate) priority: u32,
    pub(crate) curves: Vec<Curve>,
    /// Every keyframe's name and time, for `GetTimeOfKeyframe`.
    pub(crate) keyframes: Vec<Named>,
    /// Keyframes not named `Keyframe`, in time order.
    pub(crate) reached: Vec<Named>,
    pub(crate) markers: Vec<Marker>,
}

impl Clip {
    /// Read `sequence`, a KeyframeSequence. Keyframes may come in any
    /// order; their `Time` orders them.
    pub(crate) fn read(dom: &Dom, sequence: InstanceId) -> Clip {
        let mut clip = Clip {
            looped: dom.bool_property(sequence, "Loop").unwrap_or(true),
            // A sequence that never set it has the class default.
            priority: dom.enum_property(sequence, "Priority").unwrap_or(CORE),
            ..Clip::default()
        };
        for &keyframe in dom.children(sequence) {
            if !dom.is_a(keyframe, "Keyframe") {
                continue;
            }
            let time = f64::from(dom.float_property(keyframe, "Time").unwrap_or(0.0));
            clip.length = clip.length.max(time);
            let name = dom.name(keyframe).to_owned();
            // Confirmed: creator-docs AnimationTrack.KeyframeReached fires
            // for keyframes whose name isn't the default "Keyframe".
            if name != "Keyframe" {
                clip.reached.push(Named {
                    time,
                    name: name.clone(),
                });
            }
            clip.keyframes.push(Named { time, name });
            for &child in dom.children(keyframe) {
                if dom.is_a(child, "Pose") {
                    clip.read_pose(dom, child, None, time);
                } else if dom.is_a(child, "KeyframeMarker") {
                    clip.markers.push(Marker {
                        time,
                        name: dom.name(child).to_owned(),
                        value: dom.string_property(child, "Value").unwrap_or_default(),
                    });
                }
            }
        }
        for curve in &mut clip.curves {
            curve.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        clip.reached.sort_by(|a, b| a.time.total_cmp(&b.time));
        clip.markers.sort_by(|a, b| a.time.total_cmp(&b.time));
        clip
    }

    /// Add `pose` and the poses under it. A top Pose (the root part's)
    /// poses no joint: nothing holds the root part. Nor does a Pose of
    /// `Weight` 0, which only holds the poses under it (Confirmed:
    /// Roblox's 2018 "Animation Bug Fix" announcement, poses "with a
    /// weight of zero be ignored when the animation plays").
    fn read_pose(&mut self, dom: &Dom, pose: InstanceId, parent: Option<&str>, time: f64) {
        let name = dom.name(pose);
        let keyed = dom.float_property(pose, "Weight").unwrap_or(1.0) != 0.0;
        if let Some(part0) = parent.filter(|_| keyed) {
            let key = Key {
                time,
                pose: dom
                    .cframe_property(pose, "CFrame")
                    .map_or(Turned::REST, Turned::packed),
                style: Style::from_item(dom.enum_item_property(pose, "EasingStyle")),
                direction: Direction::from_item(dom.enum_item_property(pose, "EasingDirection")),
            };
            match (self.curves.iter_mut()).find(|c| c.part0 == part0 && c.part1 == name) {
                Some(curve) => curve.keys.push(key),
                None => self.curves.push(Curve {
                    part0: part0.to_owned(),
                    part1: name.to_owned(),
                    keys: vec![key],
                }),
            }
        }
        for &child in dom.children(pose) {
            if dom.is_a(child, "Pose") {
                self.read_pose(dom, child, Some(name), time);
            }
        }
    }

    /// When the first keyframe named `name` is, if there is one.
    pub(crate) fn time_of(&self, name: &str) -> Option<f64> {
        (self.keyframes.iter())
            .filter(|k| k.name == name)
            .map(|k| k.time)
            .min_by(f64::total_cmp)
    }
}

impl Curve {
    /// The joint's `Transform` at `time`: before the first pose and after
    /// the last it holds them; between two it goes from the earlier to
    /// the later as the earlier's easing says (Inference: the animation
    /// editor sets easing on a keyframe for the segment after it).
    pub(crate) fn sample(&self, time: f64) -> Turned {
        let (Some(first), Some(last)) = (self.keys.first(), self.keys.last()) else {
            return Turned::REST;
        };
        if time <= first.time {
            return first.pose;
        }
        if time >= last.time {
            return last.pose;
        }
        let next = self.keys.partition_point(|k| k.time <= time);
        let (a, b) = (&self.keys[next - 1], &self.keys[next]);
        let span = b.time - a.time;
        if span <= 0.0 {
            return b.pose;
        }
        let alpha = ease(a.style, a.direction, (time - a.time) / span);
        a.pose.toward(b.pose, alpha as f32)
    }
}
