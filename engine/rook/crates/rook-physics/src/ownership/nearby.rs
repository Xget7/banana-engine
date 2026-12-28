use std::sync::Arc;

use glam::{Vec2, Vec3, Vec3Swizzles};
use rook_dom::{Dom, InstanceId};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::Physics;
use crate::assembly::{Assembly, automatic_mechanism};
use crate::joints::constraints::{joins_automatically, tied};

const REACH_AT_JOIN: f64 = 24.0;
const GROWTH_A_SECOND: f64 = 1.05;
const FARTHEST_REACH: f64 = 1000.0;
const HELD_AFTER_A_WRITE: f64 = 3.0;
const DECIDED_EVERY: f64 = 5.0 / 60.0;

#[derive(Debug, Default)]
pub(crate) struct Nearby {
    pub(super) owners: FxHashMap<InstanceId, InstanceId>,
    held: FxHashMap<InstanceId, f64>,
    pub(super) joined: FxHashMap<InstanceId, f64>,
    now: f64,
    next: f64,
    groups: Vec<Group>,
    grouped: Option<(u64, Vec<InstanceId>)>,
    regroupings: u64,
}

#[derive(Debug)]
struct Group {
    parts: Vec<(InstanceId, f32)>,
    size: f32,
}

type HoldsAll = dyn Fn(&Dom, &[InstanceId]) -> bool + Send + Sync;

#[derive(Clone)]
pub struct Holds(Arc<HoldsAll>);

impl Holds {
    pub fn new(holds: impl Fn(&Dom, &[InstanceId]) -> bool + Send + Sync + 'static) -> Self {
        Self(Arc::new(holds))
    }
}

impl std::fmt::Debug for Holds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Holds")
    }
}

#[derive(Debug)]
pub struct Claimant {
    pub player: InstanceId,
    pub character: Option<InstanceId>,
    pub at: Option<Vec3>,
    pub holds: Option<Holds>,
}

struct Claim<'a> {
    player: InstanceId,
    at: Vec2,
    reach: f32,
    holds: Option<&'a Holds>,
}

impl Nearby {
    pub(super) fn in_use(&self) -> bool {
        self.grouped.is_some() || !self.owners.is_empty()
    }

    pub(super) fn written(&mut self, dom: &Dom, part: InstanceId) -> bool {
        if !self.owners.contains_key(&part) {
            return false;
        }
        let until = self.now + HELD_AFTER_A_WRITE;
        for member in Assembly::of(dom, part).into_iter().flat_map(|a| a.members) {
            self.owners.remove(&member.part);
            self.held.insert(member.part, until);
        }
        true
    }

    pub(super) fn forget_part(&mut self, part: InstanceId) {
        self.owners.remove(&part);
        self.held.remove(&part);
    }
}

fn reach(seconds: f64) -> f32 {
    (REACH_AT_JOIN * GROWTH_A_SECOND.powi(seconds.max(0.0) as i32)).min(FARTHEST_REACH) as f32
}

fn in_a_rig(dom: &Dom, part: InstanceId, known: &mut FxHashMap<InstanceId, bool>) -> bool {
    dom.ancestors(part)
        .filter(|&a| dom.is_a(a, "Model") && !dom.is_a(a, "WorldRoot"))
        .any(|model| {
            *known
                .entry(model)
                .or_insert_with(|| dom.find_first_child_of_class(model, "Humanoid").is_some())
        })
}

impl Physics {
    pub fn assign_nearby_owners(&mut self, dom: &Dom, now: f64, players: &[Claimant]) {
        self.ownership.refresh(dom);
        let nearby = &mut self.ownership.nearby;
        nearby.now = now;
        if now < nearby.next {
            return;
        }
        profiling::scope!("Physics::assign_nearby_owners");
        nearby.next = now + DECIDED_EVERY - 1e-6;
        nearby
            .joined
            .retain(|p, _| players.iter().any(|c| c.player == *p));
        nearby.held.retain(|_, until| *until > now);
        let claims: Vec<Claim> = players
            .iter()
            .filter_map(|c| {
                let joined = *nearby.joined.entry(c.player).or_insert(now);
                Some(Claim {
                    player: c.player,
                    at: c.at?.xz(),
                    reach: reach(now - joined),
                    holds: c.holds.as_ref(),
                })
            })
            .collect();
        if claims.is_empty() && nearby.owners.is_empty() {
            return;
        }
        let characters: Vec<InstanceId> = players.iter().filter_map(|c| c.character).collect();
        let stale = (nearby.grouped.as_ref())
            .is_none_or(|(at, who)| *at < self.ownership.regrouped || *who != characters);
        let mut changed = stale && self.group_loose_parts(dom, characters);
        changed |= self.claim(dom, &claims);
        self.ownership.revision += u64::from(changed);
    }

    fn group_loose_parts(&mut self, dom: &Dom, characters: Vec<InstanceId>) -> bool {
        profiling::scope!("Physics::group_loose_parts");
        let end = dom.journal().end();
        if self.ownership.nearby.grouped.is_none() && self.cursor < end {
            self.ownership.regrouped = end;
        }
        let carried = |part: InstanceId| (characters.iter()).any(|&m| dom.is_ancestor_of(m, part));
        let mut rigs = FxHashMap::default();
        let mut seen = FxHashSet::default();
        let mut groups = Vec::new();
        for body in self.bodies.values() {
            let asm = &body.asm;
            let root = asm.root();
            if asm.anchored
                || asm.members.iter().any(|m| dom.is_destroyed(m.part))
                || seen.contains(&root)
                || carried(root)
                || in_a_rig(dom, root, &mut rigs)
            {
                continue;
            }
            let alone = asm.hinges.is_empty()
                && (asm.members.iter()).all(|m| tied(dom, m.part, joins_automatically).is_empty());
            let parts: Vec<InstanceId> = if alone {
                asm.members.iter().map(|m| m.part).collect()
            } else {
                automatic_mechanism(dom, root)
            };
            seen.extend(parts.iter().copied());
            if !alone && parts.iter().any(|&p| carried(p)) {
                continue;
            }
            let size = (parts.iter())
                .filter_map(|&p| dom.vector3_property(p, "Size"))
                .map(|s| s.xz().length() / 2.0)
                .fold(0.0, f32::max);
            let parts = (parts.iter())
                .map(|&p| (p, self.part_mass(dom, p)))
                .collect();
            groups.push(Group { parts, size });
        }
        let grouped: FxHashSet<InstanceId> = (groups.iter())
            .flat_map(|g| g.parts.iter().map(|&(p, _)| p))
            .collect();
        let nearby = &mut self.ownership.nearby;
        let owned = nearby.owners.len();
        nearby.owners.retain(|p, _| grouped.contains(p));
        nearby.groups = groups;
        nearby.grouped = Some((self.cursor, characters));
        nearby.regroupings += 1;
        nearby.owners.len() != owned
    }

    fn claim(&mut self, dom: &Dom, claims: &[Claim<'_>]) -> bool {
        let by_part = &self.ownership.by_part;
        let Nearby {
            owners,
            held,
            groups,
            ..
        } = &mut self.ownership.nearby;
        let mut changed = false;
        let mut parts = Vec::new();
        for group in groups.iter() {
            parts.clear();
            parts.extend(group.parts.iter().map(|&(p, _)| p));
            let kept =
                (group.parts.iter()).any(|(p, _)| held.contains_key(p) || by_part.contains_key(p));
            let (mut sum, mut mass) = (Vec3::ZERO, 0.0);
            for &(part, weight) in &group.parts {
                if let Some(cf) = dom.cframe_property(part, "CFrame") {
                    sum += cf.position * weight;
                    mass += weight;
                }
            }
            let middle = (sum / mass).xz();
            let owner = (claims.iter())
                .filter(|_| !kept && mass > 0.0)
                .map(|c| (middle.distance(c.at), c))
                .filter(|(gap, c)| gap + group.size <= c.reach)
                .filter(|(_, c)| c.holds.is_none_or(|holds| (holds.0)(dom, &parts)))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, c)| c.player);
            for &(part, _) in &group.parts {
                if owners.get(&part).copied() != owner {
                    changed = true;
                    match owner {
                        Some(owner) => owners.insert(part, owner),
                        None => owners.remove(&part),
                    };
                }
            }
        }
        changed
    }

    pub fn nearby_regroupings(&self) -> u64 {
        self.ownership.nearby.regroupings
    }

    pub fn note_server_write(&mut self, dom: &Dom, part: InstanceId) {
        self.ownership.revision += u64::from(self.ownership.nearby.written(dom, part));
    }

    pub fn nearby_owner(&self, dom: &Dom, part: InstanceId) -> Option<InstanceId> {
        let owner = self.ownership.nearby.owners.get(&part).copied();
        owner.filter(|_| !dom.is_destroyed(part))
    }

    pub fn nearby_owners<'a>(
        &'a self,
        dom: &'a Dom,
    ) -> impl Iterator<Item = (InstanceId, InstanceId)> + 'a {
        (self.ownership.nearby.owners.iter())
            .filter(|&(&part, _)| !dom.is_destroyed(part))
            .map(|(&part, &player)| (part, player))
    }

    pub fn pass_over_owner_writes(&mut self, dom: &Dom) {
        self.ownership.cursor = dom.journal().end();
    }
}
