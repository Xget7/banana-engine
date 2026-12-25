//! HapticEffect's script state: the waveform keys SetWaveformKeys stored.
//! Kept by instance id, like FloatCurve's keys, and dropped when the instance
//! is destroyed.

use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use crate::types::float_curve::FloatKey;

#[derive(Debug, Default, Clone)]
pub(crate) struct Haptics {
    keys: FxHashMap<InstanceId, Vec<FloatKey>>,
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

    pub(crate) fn forget(&mut self, effect: InstanceId) {
        self.keys.remove(&effect);
    }
}
