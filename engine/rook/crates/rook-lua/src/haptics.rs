//! HapticEffect's script state: the waveform keys SetWaveformKeys stored
//! and the playback a Play started. Kept by instance id, like FloatCurve's
//! keys, and dropped when the instance is destroyed.
//!
//! Rook has no haptic output hardware, so a playback only decides when the
//! Ended event would be delivered; nothing vibrates. Creator-docs gives no
//! duration for the built-in effect types, so only a Custom waveform, whose
//! last key time is its length, has an end (Inference).

use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use crate::types::float_curve::FloatKey;

/// One Play, identified so a timer it scheduled can tell it was replaced
/// or stopped.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Playback {
    pub(crate) generation: u64,
    pub(crate) active: bool,
}

#[derive(Debug, Default, Clone)]
pub(crate) struct Haptics {
    keys: FxHashMap<InstanceId, Vec<FloatKey>>,
    playback: FxHashMap<InstanceId, Playback>,
}

impl Haptics {
    /// The waveform keys, sorted by time.
    pub(crate) fn keys(&self, effect: InstanceId) -> &[FloatKey] {
        self.keys.get(&effect).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn set_keys(&mut self, effect: InstanceId, keys: Vec<FloatKey>) {
        if keys.is_empty() {
            self.keys.remove(&effect);
        } else {
            self.keys.insert(effect, keys);
        }
    }

    /// Start a playback, replacing any earlier one, and return its
    /// generation.
    pub(crate) fn play(&mut self, effect: InstanceId) -> u64 {
        let playback = self.playback.entry(effect).or_insert(Playback {
            generation: 0,
            active: false,
        });
        playback.generation = playback.generation.wrapping_add(1);
        playback.active = true;
        playback.generation
    }

    /// Stop the playback if one is running. Returns whether it was.
    pub(crate) fn stop(&mut self, effect: InstanceId) -> bool {
        let Some(playback) = self.playback.get_mut(&effect) else {
            return false;
        };
        if !playback.active {
            return false;
        }
        playback.generation = playback.generation.wrapping_add(1);
        playback.active = false;
        true
    }

    /// Whether the playback of this generation is still the current one;
    /// takes it if so, as completing stops it.
    pub(crate) fn complete(&mut self, effect: InstanceId, generation: u64) -> bool {
        let Some(playback) = self.playback.get_mut(&effect) else {
            return false;
        };
        if !playback.active || playback.generation != generation {
            return false;
        }
        playback.active = false;
        true
    }

    pub(crate) fn forget(&mut self, effect: InstanceId) {
        self.keys.remove(&effect);
        self.playback.remove(&effect);
    }
}
