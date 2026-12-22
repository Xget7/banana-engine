use super::*;

#[derive(Debug, Default)]
pub(crate) struct Passing {
    pairs_of: FxHashMap<InstanceId, [InstanceId; 2]>,
    pairs: FxHashMap<[InstanceId; 2], u32>,
    parts: FxHashMap<InstanceId, u32>,
}

fn release<K: std::hash::Hash + Eq>(counts: &mut FxHashMap<K, u32>, key: K) {
    if let std::collections::hash_map::Entry::Occupied(mut held) = counts.entry(key) {
        *held.get_mut() -= 1;
        if *held.get() == 0 {
            held.remove();
        }
    }
}

impl Passing {
    pub(crate) fn set(
        &mut self,
        constraint: InstanceId,
        pair: Option<[InstanceId; 2]>,
    ) -> Vec<InstanceId> {
        let pair = pair.map(|[a, b]| [a.min(b), a.max(b)]);
        let old = match pair {
            Some(pair) => self.pairs_of.insert(constraint, pair),
            None => self.pairs_of.remove(&constraint),
        };
        if old == pair {
            return Vec::new();
        }
        if let Some(pair) = pair {
            *self.pairs.entry(pair).or_default() += 1;
            for part in pair {
                *self.parts.entry(part).or_default() += 1;
            }
        }
        if let Some(old) = old {
            release(&mut self.pairs, old);
            for part in old {
                release(&mut self.parts, part);
            }
        }
        old.into_iter().chain(pair).flatten().collect()
    }

    pub(crate) fn holds(&self, part: InstanceId) -> bool {
        self.parts.contains_key(&part)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    pub(crate) fn passes(&self, a: InstanceId, b: InstanceId) -> bool {
        self.pairs.contains_key(&[a.min(b), a.max(b)])
    }
}
