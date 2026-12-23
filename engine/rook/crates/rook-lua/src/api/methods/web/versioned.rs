use rustc_hash::FxHashMap;

use super::memory_store_value::reached;

pub(super) trait Expires {
    fn expires_at(&self) -> f64;
}

#[derive(Debug)]
pub(super) struct Versioned<T> {
    pub(super) items: FxHashMap<String, T>,
    versions: FxHashMap<String, u64>,
    next_version: u64,
}

impl<T> Default for Versioned<T> {
    fn default() -> Self {
        Self {
            items: FxHashMap::default(),
            versions: FxHashMap::default(),
            next_version: 0,
        }
    }
}

impl<T: Expires> Versioned<T> {
    pub(super) fn bump(&mut self, key: &str) {
        self.next_version += 1;
        self.versions.insert(key.to_owned(), self.next_version);
    }

    pub(super) fn expire(&mut self, now: f64) {
        let expired: Vec<String> = self
            .items
            .iter()
            .filter(|(_, item)| reached(now, item.expires_at()))
            .map(|(key, _)| key.clone())
            .collect();
        for key in expired {
            self.items.remove(&key);
            self.bump(&key);
        }
    }

    pub(super) fn version(&self, key: &str) -> u64 {
        self.versions.get(key).copied().unwrap_or(0)
    }
}
