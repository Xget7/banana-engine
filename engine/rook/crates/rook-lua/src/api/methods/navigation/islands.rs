use glam::{Vec2, Vec3, Vec3Swizzles};
use rustc_hash::FxHashMap;

use super::geometry::{NavSnapshot, SnapshotPart};

const WALK_GAP: f32 = 4.0;
const WALK_RISE: f32 = 3.0;
const JUMP_GAP: f32 = 16.0;
const JUMP_RISE: f32 = 8.0;

struct Patch {
    lo: Vec2,
    hi: Vec2,
    low: f32,
    high: f32,
}

impl Patch {
    fn of(part: &SnapshotPart) -> Option<Self> {
        let (lo, hi) = part.boxed()?;
        Some(Self {
            lo: lo.xz(),
            hi: hi.xz(),
            low: if part.is_level() { hi.y } else { lo.y },
            high: hi.y,
        })
    }

    fn is_near(&self, lo: Vec2, hi: Vec2, gap: f32) -> bool {
        (self.lo - gap).cmple(hi).all() && (lo - gap).cmple(self.hi).all()
    }
}

pub(super) struct Islands {
    patches: Vec<Patch>,
    next: Vec<Vec<usize>>,
    known: FxHashMap<Vec<usize>, Vec<bool>>,
}

impl Islands {
    pub(super) fn read(snapshot: &NavSnapshot, jumps: bool) -> Self {
        let mut patches: Vec<Patch> = snapshot.parts().iter().filter_map(Patch::of).collect();
        patches.sort_by(|a, b| a.lo.x.total_cmp(&b.lo.x));
        let (gap, rise) = if jumps {
            (JUMP_GAP, JUMP_RISE)
        } else {
            (WALK_GAP, WALK_RISE)
        };
        let joins = |from: &Patch, to: &Patch| {
            to.low - from.high <= rise && (jumps || from.low - to.high <= rise)
        };
        let mut next = vec![Vec::new(); patches.len()];
        let mut beside: Vec<usize> = Vec::new();
        for (index, patch) in patches.iter().enumerate() {
            beside.retain(|&other| patches[other].hi.x + gap >= patch.lo.x);
            for &other in &beside {
                let known = &patches[other];
                if !patch.is_near(known.lo, known.hi, gap) {
                    continue;
                }
                if joins(known, patch) {
                    next[other].push(index);
                }
                if joins(patch, known) {
                    next[index].push(other);
                }
            }
            beside.push(index);
        }
        Self {
            patches,
            next,
            known: FxHashMap::default(),
        }
    }

    pub(super) fn under(&self, point: Vec3, across: f32, along: f32) -> Vec<usize> {
        self.patches
            .iter()
            .enumerate()
            .filter(|(_, patch)| {
                patch.is_near(point.xz(), point.xz(), across)
                    && patch.low - along <= point.y
                    && point.y <= patch.high + along
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub(super) fn reach(&mut self, from: &[usize]) -> &[bool] {
        if !self.known.contains_key(from) {
            let mut reached = vec![false; self.patches.len()];
            let mut open = from.to_vec();
            while let Some(index) = open.pop() {
                if !std::mem::replace(&mut reached[index], true) {
                    open.extend(self.next[index].iter().filter(|&&to| !reached[to]));
                }
            }
            self.known.insert(from.to_vec(), reached);
        }
        &self.known[from]
    }
}
