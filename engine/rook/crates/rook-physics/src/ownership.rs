//! Who scripts made simulate a mechanism (`BasePart:SetNetworkOwner`),
//! kept by physics as the owner of assemblies

use rook_dom::{Change, Dom, InstanceId};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::hash_map::Entry;

use crate::Physics;
use crate::assembly::{Assembly, setting_mechanism};
use crate::joints::constraints::{attachment, attachments, passes_settings};
use crate::joints::{endpoints, is_joint};

mod nearby;
pub use nearby::{Claimant, Holds};

/// Who simulates an assembly a script set: a player's client, or the
/// server (`None`).
pub type Owner = Option<InstanceId>;

const OWNERSHIP_PROPERTIES: [&str; 20] = [
    "Anchored",
    "Attachment0",
    "Attachment1",
    "Character",
    "CustomPhysicalProperties",
    "Enabled",
    "ForceLimitMode",
    "IsKinematic",
    "Massless",
    "Material",
    "MaxForce",
    "MaxTorque",
    "Mode",
    "Name",
    "Part0",
    "Part1",
    "PrimaryPart",
    "RigidityEnabled",
    "RootPriority",
    "Size",
];

fn holds_parts(dom: &Dom, id: InstanceId) -> bool {
    const CLASSES: [&str; 6] = [
        "Attachment",
        "Constraint",
        "Humanoid",
        "JointInstance",
        "PVInstance",
        "WeldConstraint",
    ];
    dom.is_destroyed(id) || CLASSES.iter().any(|class| dom.is_a(id, class))
}

#[derive(Debug, Default)]
pub(crate) struct Ownership {
    /// The setting each set part's assembly holds, by part.
    by_part: FxHashMap<InstanceId, u32>,
    sets: FxHashMap<u32, Set>,
    next: u32,
    /// How far the journal has been read for changes that reset settings.
    cursor: u64,
    revision: u64,
    regrouped: u64,
    nearby: nearby::Nearby,
}

#[derive(Debug)]
struct Set {
    owner: Owner,
    parts: Vec<InstanceId>,
}

impl Ownership {
    fn clear(&mut self, part: InstanceId) {
        let Some(set) = self
            .by_part
            .remove(&part)
            .and_then(|id| self.sets.remove(&id))
        else {
            return;
        };
        for p in set.parts {
            self.by_part.remove(&p);
        }
    }

    fn release(&mut self, dom: &Dom, part: InstanceId, released: &mut FxHashSet<InstanceId>) {
        if self.by_part.is_empty() || released.contains(&part) {
            return;
        }
        let connected = setting_mechanism(dom, part);
        if connected.is_empty() {
            self.clear(part);
            return;
        }
        for p in connected {
            released.insert(p);
            self.drop_part(p);
        }
    }

    fn tie(
        &mut self,
        dom: &Dom,
        [a, b]: [Option<InstanceId>; 2],
        released: &mut FxHashSet<InstanceId>,
    ) {
        let set_of = |part: Option<InstanceId>| part.and_then(|p| self.by_part.get(&p).copied());
        let (first, second) = (set_of(a), set_of(b));
        if first == second {
            return;
        }
        if let (Some(first), Some(second)) = (first, second)
            && self.sets[&first].owner == self.sets[&second].owner
            && let Some(joined) = self.sets.remove(&second)
            && let Some(set) = self.sets.get_mut(&first)
        {
            for &p in &joined.parts {
                self.by_part.insert(p, first);
            }
            set.parts.extend(joined.parts);
            return;
        }
        for part in [a, b].into_iter().flatten() {
            self.release(dom, part, released);
        }
    }

    fn drop_part(&mut self, part: InstanceId) {
        let Some(id) = self.by_part.remove(&part) else {
            return;
        };
        if let Entry::Occupied(mut set) = self.sets.entry(id) {
            set.get_mut().parts.retain(|&p| p != part);
            if set.get().parts.is_empty() {
                set.remove();
            }
        }
    }

    /// Whether the setting `part` is under is for one assembly alone, the
    /// one `part` is in now.
    fn is_lone(&self, dom: &Dom, part: InstanceId) -> bool {
        let Some(set) = self.by_part.get(&part).map(|id| &self.sets[id]) else {
            return false;
        };
        Assembly::of(dom, part)
            .is_none_or(|asm| (set.parts.iter()).all(|p| asm.members.iter().any(|m| m.part == *p)))
    }

    /// Reset the settings of mechanisms the journal shows joined, split
    /// or anchored since the last call.
    fn refresh(&mut self, dom: &Dom) {
        let end = dom.journal().end();
        if self.by_part.is_empty() && !self.nearby.in_use() {
            self.cursor = end;
            return;
        }
        let db = dom.database();
        let mut reset = Vec::new();
        let mut made = Vec::new();
        let mut released = FxHashSet::default();
        let tied = |id: InstanceId, made: &mut Vec<[Option<InstanceId>; 2]>| {
            if passes_settings(dom, id)
                && let Some(ends) = attachments(dom, id)
            {
                made.push(ends.map(|a| attachment(dom, a).map(|end| end.0)));
            }
        };
        let joins = |id| is_joint(dom, id) && !dom.is_a(id, "Constraint");
        for (position, change) in (self.cursor..).zip(dom.journal().since(self.cursor)) {
            let mut anchored = false;
            let regroups = match change {
                Change::Property { property, .. } => {
                    OWNERSHIP_PROPERTIES.contains(&db.property(*property).name)
                }
                Change::Reparented { subtree, .. } => subtree.iter().any(|&i| holds_parts(dom, i)),
                Change::Destroyed(_) => true,
                _ => false,
            };
            if regroups {
                self.revision += 1;
                self.regrouped = position + 1;
            }
            match change {
                Change::Property { id, property } => match db.property(*property).name {
                    // Anchoring one assembly of a mechanism leaves the
                    // setting to the others, and to it once it's
                    // unanchored (creator-docs "Network ownership").
                    "Anchored" if self.is_lone(dom, *id) => {
                        anchored = true;
                        reset.push(*id);
                    }
                    "Part0" | "Part1" | "Enabled" if joins(*id) => {
                        reset.extend(endpoints(dom, *id).into_iter().flatten());
                    }
                    "Attachment0" | "Attachment1" | "Enabled" => tied(*id, &mut made),
                    "CFrame" | "AssemblyLinearVelocity" | "AssemblyAngularVelocity"
                        if !dom.journal().is_motion(position) =>
                    {
                        self.revision += u64::from(self.nearby.written(dom, *id));
                    }
                    _ => {}
                },
                Change::Reparented { subtree, .. } => {
                    for &i in subtree {
                        if joins(i) {
                            reset.extend(endpoints(dom, i).into_iter().flatten());
                        } else {
                            tied(i, &mut made);
                        }
                    }
                }
                Change::Destroyed(id) => {
                    self.drop_part(*id);
                    self.nearby.forget_part(*id);
                }
                _ => {}
            }
            for part in reset.drain(..) {
                if anchored {
                    self.clear(part);
                } else {
                    self.release(dom, part, &mut released);
                }
            }
            for ends in made.drain(..) {
                self.tie(dom, ends, &mut released);
            }
        }
        self.cursor = end;
    }
}

impl Physics {
    /// Read the journal for changes that send set assemblies back to
    /// automatic ownership: one of the journal's readers
    /// (`rook_engine::DataModel::read_journal`), and run before every
    /// question about ownership so scripts see a reset at once.
    pub fn note_ownership(&mut self, dom: &Dom) {
        self.ownership.refresh(dom);
    }

    pub fn ownership_revision(&mut self, dom: &Dom) -> Option<u64> {
        self.ownership.refresh(dom);
        let used = !self.ownership.by_part.is_empty() || !self.ownership.nearby.owners.is_empty();
        used.then_some(self.ownership.revision)
    }

    /// What a script set `part`'s mechanism to (`Some(owner)`), or `None`
    /// while ownership is automatic.
    pub fn network_setting(&mut self, dom: &Dom, part: InstanceId) -> Option<Owner> {
        self.ownership.refresh(dom);
        let id = self.ownership.by_part.get(&part)?;
        Some(self.ownership.sets[id].owner)
    }

    /// Set who simulates `part`'s mechanism (`Some`), or make it automatic
    /// again (`None`): every part of each of its assemblies as they are
    /// now.
    pub fn set_network_owner(&mut self, dom: &Dom, part: InstanceId, setting: Option<Owner>) {
        self.ownership.refresh(dom);
        self.ownership.revision += 1;
        let mut parts = setting_mechanism(dom, part);
        if parts.is_empty() {
            parts.push(part);
        }
        for &p in &parts {
            self.ownership.drop_part(p);
            self.ownership.nearby.owners.remove(&p);
        }
        self.ownership.nearby.settle(&parts);
        let Some(owner) = setting else {
            return;
        };
        let o = &mut self.ownership;
        let id = o.next;
        o.next = o.next.wrapping_add(1);
        for &p in &parts {
            o.by_part.insert(p, id);
        }
        o.sets.insert(id, Set { owner, parts });
    }

    /// Every part a script set the owner of, with its owner, in no order.
    pub fn network_settings(&mut self, dom: &Dom) -> Vec<(InstanceId, Owner)> {
        self.ownership.refresh(dom);
        let o = &self.ownership;
        o.by_part
            .iter()
            .map(|(&part, id)| (part, o.sets[id].owner))
            .collect()
    }

    /// `player` left: what it was set to simulate goes back to automatic
    /// (Inference: there is no client left to simulate it).
    pub fn forget_network_owner(&mut self, player: InstanceId) {
        let o = &mut self.ownership;
        o.revision += 1;
        o.nearby.owners.retain(|_, p| *p != player);
        o.nearby.joined.remove(&player);
        let gone: Vec<u32> = (o.sets.iter())
            .filter(|(_, s)| s.owner == Some(player))
            .map(|(&id, _)| id)
            .collect();
        for id in gone {
            if let Some(set) = o.sets.remove(&id) {
                for p in set.parts {
                    o.by_part.remove(&p);
                }
            }
        }
    }
}
