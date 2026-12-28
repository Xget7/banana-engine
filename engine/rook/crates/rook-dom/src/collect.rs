//! Freeing destroyed instances once nothing holds them, as Roblox frees a
//! destroyed instance once nothing, Lua included, references it. Two steps a
//! trim apart, so every reader drops an instance before its slot goes:
//! [`Dom::announce_collectable`] records [`Change::Collected`], the next
//! trim's [`Dom::free_collected`] frees what is still unheld. What holds an
//! instance is in docs/design/architecture/data-model.md#structure.

use super::*;
use crate::properties::{content_target, ref_target};
use rustc_hash::FxHashSet;
use std::cell::LazyCell;

const LINGERING_PER_TRIM: usize = 512;

impl Dom {
    pub fn abandon(&mut self, id: InstanceId) {
        if self.instances.get(id).is_some_and(|i| !i.destroyed) {
            self.destroyed.push(id);
        }
    }

    pub fn held_destroyed(&self) -> usize {
        self.lingering.len()
    }

    /// Free the instances announced at the last trim that nothing holds
    /// yet, returning them. Those held again stay destroyed, checked again
    /// at the next trim.
    pub fn free_collected(&mut self, held: impl Fn(InstanceId) -> bool) -> Vec<InstanceId> {
        let collecting = std::mem::take(&mut self.collecting);
        let (free, kept) = self.split_unheld(collecting, &held);
        self.destroyed.extend(kept);
        for &id in &free {
            let inst = &mut self.instances[id];
            inst.parent = None;
            inst.children = Default::default();
        }
        for &id in &free {
            self.free(id);
        }
        free
    }

    /// Record [`Change::Collected`] for each destroyed instance nothing
    /// holds, to be freed at the next trim. Recorded after that trim's
    /// cut, so every reader sees it before the slot goes.
    pub fn announce_collectable(&mut self, held: impl Fn(InstanceId) -> bool) {
        if !self.journal.is_enabled() {
            // Readers couldn't hear of it; the next trim checks again.
            return;
        }
        let mut candidates = std::mem::take(&mut self.destroyed);
        let every = self.lingering_wait == 0;
        if every {
            candidates.append(&mut self.lingering);
        } else {
            self.lingering_wait -= 1;
        }
        let (unheld, kept) = self.split_unheld(candidates, &held);
        self.lingering.extend(kept);
        if every {
            self.lingering_wait = self.lingering.len() / LINGERING_PER_TRIM;
        }
        for &id in &unheld {
            self.journal.push(Change::Collected(id));
        }
        self.collecting = unheld;
    }

    /// Split `candidates` (destroyed instances) into those nothing holds
    /// and the rest.
    fn split_unheld(
        &self,
        mut candidates: Vec<InstanceId>,
        held: &impl Fn(InstanceId) -> bool,
    ) -> (Vec<InstanceId>, Vec<InstanceId>) {
        let mut candidate = FxHashSet::default();
        candidates.retain(|&id| self.instances.contains_key(id) && candidate.insert(id));
        let mut kept = FxHashSet::default();
        let by_attribute = LazyCell::new(|| self.holders_by_attribute());
        let mut pending: Vec<InstanceId> = candidates
            .iter()
            .copied()
            .filter(|&id| {
                held(id)
                    || self.holders(id).any(|h| !candidate.contains(&h))
                    || (by_attribute.get(&id).into_iter().flatten()).any(|h| !candidate.contains(h))
            })
            .collect();
        while let Some(id) = pending.pop() {
            if kept.insert(id) {
                pending.extend(self.holds(id).filter(|h| candidate.contains(h)));
            }
        }
        candidates.into_iter().partition(|id| !kept.contains(id))
    }

    /// What `id` holds: its parent, children and reference targets.
    fn holds(&self, id: InstanceId) -> impl Iterator<Item = InstanceId> + '_ {
        let inst = &self.instances[id];
        inst.parent
            .into_iter()
            .chain(inst.children.as_slice().iter().copied())
            .chain(inst.properties.iter().filter_map(|(_, v)| ref_target(v)))
            .chain(
                inst.properties
                    .iter()
                    .filter_map(|(_, v)| content_target(v)),
            )
            .chain(self.attribute_targets(id))
    }

    fn holders(&self, id: InstanceId) -> impl Iterator<Item = InstanceId> + '_ {
        let inst = &self.instances[id];
        inst.parent
            .into_iter()
            .chain(inst.children.as_slice().iter().copied())
            .chain(self.referrers(id).iter().map(|r| r.0))
            .chain(self.content_referrers(id).iter().map(|r| r.0))
    }

    /// Take `id` out of the arena. Nothing holds it, so it has no parent or
    /// children (a destroyed instance leaves its parent, and a child would
    /// hold it).
    fn free(&mut self, id: InstanceId) {
        let inst = self.instances.remove(id).expect("collected instance");
        debug_assert!(inst.parent.is_none() && inst.children.as_slice().is_empty());
        for (property, value) in inst.properties.iter() {
            self.unlink(id, property, value);
        }
        self.referrers.remove(&id);
        self.content_referrers.remove(&id);
        self.forget_attribute_refs(id);
        self.drawn.remove(&id);
        self.voxels.remove(&id);
        self.kept_properties.remove(&id);
        self.editable_meshes.remove(&id);
        self.texture_transfers.remove(&id);
        if self.editable_images.remove(&id).is_some() {
            self.editable_image_edits.insert(id);
        }
        self.untag_all(id, &inst.tags);
        self.forget_class(id, inst.class);
        #[cfg(debug_assertions)]
        self.freed.insert(id);
    }

    /// Fail in debug builds when `id` was freed: whoever read it kept it
    /// past its [`Change::Collected`].
    #[cfg_attr(not(debug_assertions), expect(clippy::unused_self))]
    pub(crate) fn check_not_freed(&self, id: InstanceId) {
        #[cfg(debug_assertions)]
        assert!(
            self.freed.is_empty() || !self.freed.contains(&id),
            "{id:?} was read after it was collected"
        );
        #[cfg(not(debug_assertions))]
        let _ = id;
    }
}
