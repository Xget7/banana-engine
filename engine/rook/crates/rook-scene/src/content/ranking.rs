//! Ranking the files still loading by their nearest waiting part, a
//! frame's share of parts at a time. A large place has hundreds of
//! thousands of waiting parts, and ranking them all in the frame the
//! camera moved stalled it for tens of milliseconds.

use rook_dom::InstanceId;

/// How many waiting parts a frame measures: a count, not a time, so a run
/// stepped when told ranks the same way every time.
pub(crate) const RANKED_PER_FRAME: usize = 8192;

#[derive(Debug)]
pub(crate) struct Ranking<K> {
    files: Vec<K>,
    file: Option<K>,
    parts: Vec<InstanceId>,
    nearest: Option<f32>,
}

impl<K> Default for Ranking<K> {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            file: None,
            parts: Vec::new(),
            nearest: None,
        }
    }
}

impl<K> Ranking<K> {
    pub(crate) fn start(&mut self, files: impl Iterator<Item = K>) {
        *self = Self {
            files: files.collect(),
            ..Self::default()
        };
    }

    pub(crate) fn is_done(&self) -> bool {
        self.files.is_empty() && self.file.is_none()
    }

    /// Leave out parts that are gone.
    pub(crate) fn retain(&mut self, keep: impl FnMut(&InstanceId) -> bool) {
        self.parts.retain(keep);
    }

    /// Measure up to `budget` parts and hand each file whose parts are all
    /// measured to `ranked`, with the distance of the nearest one.
    pub(crate) fn advance(
        &mut self,
        mut budget: usize,
        parts_of: impl Fn(&K) -> Vec<InstanceId>,
        distance: impl Fn(InstanceId) -> Option<f32>,
        mut ranked: impl FnMut(&K, f32),
    ) {
        while budget > 0 {
            if self.file.is_none() {
                let Some(file) = self.files.pop() else {
                    return;
                };
                self.parts = parts_of(&file);
                self.nearest = None;
                self.file = Some(file);
                budget -= 1;
            }
            let left = self.parts.len().saturating_sub(budget);
            budget -= self.parts.len() - left;
            for part in self.parts.drain(left..) {
                if let Some(d) = distance(part) {
                    self.nearest = Some(self.nearest.map_or(d, |n| n.min(d)));
                }
            }
            if self.parts.is_empty()
                && let Some(file) = self.file.take()
                && let Some(nearest) = self.nearest
            {
                ranked(&file, nearest);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However few parts a frame measures, every file ends with the
    /// distance of its nearest part, and no frame measures more than its
    /// share.
    #[test]
    fn files_rank_by_their_nearest_part_over_several_frames() {
        let mut dom = rook_dom::Dom::new();
        let ids: Vec<InstanceId> = (0..10).map(|_| dom.create_unknown("Part")).collect();
        let far = |id: InstanceId| ids.iter().position(|&i| i == id).map(|i| 10.0 - i as f32);
        let parts_of = |file: &usize| match file {
            0 => ids[..7].to_vec(),
            1 => Vec::new(),
            _ => ids[5..].to_vec(),
        };
        for budget in [1, 3, 100] {
            let mut ranking = Ranking::default();
            ranking.start(0..3);
            let mut ranked = Vec::new();
            while !ranking.is_done() {
                let measured = std::cell::Cell::new(0);
                let distance = |id| {
                    measured.set(measured.get() + 1);
                    far(id)
                };
                ranking.advance(budget, parts_of, distance, |&file, d| {
                    ranked.push((file, d))
                });
                assert!(measured.get() <= budget);
            }
            ranked.sort_by_key(|r| r.0);
            assert_eq!(ranked, [(0, 4.0), (2, 1.0)], "budget {budget}");
        }
    }
}
