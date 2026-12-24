use rook_dom::InstanceId;
use rook_reflection::PropertyId;
use rustc_hash::{FxHashMap, FxHashSet};

pub(crate) type Key = (InstanceId, PropertyId);

#[derive(Debug, Default)]
pub(crate) struct Refs {
    by_holder: FxHashMap<InstanceId, FxHashMap<PropertyId, InstanceId>>,
    by_target: FxHashMap<InstanceId, FxHashSet<Key>>,
}

impl Refs {
    pub(crate) fn has_target(&self, target: InstanceId) -> bool {
        self.by_target.contains_key(&target)
    }

    pub(crate) fn to(&self, target: InstanceId) -> Vec<Key> {
        (self.by_target.get(&target).into_iter().flatten())
            .copied()
            .collect()
    }

    pub(crate) fn insert(&mut self, key: Key, target: InstanceId) {
        self.remove(key);
        self.by_holder
            .entry(key.0)
            .or_default()
            .insert(key.1, target);
        self.by_target.entry(target).or_default().insert(key);
    }

    pub(crate) fn remove(&mut self, key: Key) {
        if let Some(target) = self.remove_held(key) {
            self.remove_keyed(target, key);
        }
    }

    pub(crate) fn drop_target(&mut self, target: InstanceId) {
        for key in self.by_target.remove(&target).into_iter().flatten() {
            self.remove_held(key);
        }
    }

    pub(crate) fn drop_holder(&mut self, holder: InstanceId) {
        for (property, target) in self.by_holder.remove(&holder).into_iter().flatten() {
            self.remove_keyed(target, (holder, property));
        }
    }

    fn remove_held(&mut self, (holder, property): Key) -> Option<InstanceId> {
        let held = self.by_holder.get_mut(&holder)?;
        let target = held.remove(&property)?;
        if held.is_empty() {
            self.by_holder.remove(&holder);
        }
        Some(target)
    }

    fn remove_keyed(&mut self, target: InstanceId, key: Key) {
        if let Some(keys) = self.by_target.get_mut(&target) {
            keys.remove(&key);
            if keys.is_empty() {
                self.by_target.remove(&target);
            }
        }
    }
}
