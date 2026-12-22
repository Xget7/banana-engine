//! Who scripts made simulate a mechanism (`BasePart:SetNetworkOwner`),
//! kept by physics as the owner of assemblies
//! (docs/behavior/physics/ownership.md). A setting is for every assembly of
//! the part's mechanism, and holds the parts as they were when it was made:
//! a joint made or broken on one of them, a constraint that comes to tie
//! one, or anchoring a part of a lone assembly, sends them all back to
//! automatic, as Roblox does (measured). Leaving Workspace and coming back
//! keeps it (measured).

use rook_dom::{Change, Dom, InstanceId};
use rustc_hash::FxHashMap;
use std::collections::hash_map::Entry;

use crate::Physics;
use crate::assembly::{Assembly, mechanism};
use crate::joints::constraints::{attachment, attachments};
use crate::joints::{endpoints, is_joint};

/// Who simulates an assembly a script set: a player's client, or the
/// server (`None`).
pub type Owner = Option<InstanceId>;

#[derive(Debug, Default)]
pub(crate) struct Ownership {
    /// The setting each set part's assembly holds, by part.
    by_part: FxHashMap<InstanceId, u32>,
    sets: FxHashMap<u32, Set>,
    next: u32,
    /// How far the journal has been read for changes that reset settings.
    cursor: u64,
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
        if self.by_part.is_empty() {
            self.cursor = end;
            return;
        }
        let db = dom.database();
        let mut reset = Vec::new();
        // The parts `id` ties now, if it's a constraint between
        // attachments: one that came to tie them resets them, one that
        // stopped (removed, disabled) doesn't (measured).
        let tied = |id: InstanceId, reset: &mut Vec<InstanceId>| {
            if dom.is_a(id, "Constraint") {
                let ends = attachments(dom, id).into_iter().flatten();
                reset.extend(ends.filter_map(|a| Some(attachment(dom, a)?.0)));
            }
        };
        let joins = |id| is_joint(dom, id) && !dom.is_a(id, "Constraint");
        for change in dom.journal().since(self.cursor) {
            match change {
                Change::Property { id, property } => match db.property(*property).name {
                    // Anchoring one assembly of a mechanism leaves the
                    // setting to the others, and to it once it's
                    // unanchored (creator-docs "Network ownership").
                    "Anchored" if self.is_lone(dom, *id) => reset.push(*id),
                    "Part0" | "Part1" | "Enabled" if joins(*id) => {
                        reset.extend(endpoints(dom, *id).into_iter().flatten());
                    }
                    "Attachment0" | "Attachment1" | "Enabled" => tied(*id, &mut reset),
                    _ => {}
                },
                Change::Reparented { subtree, .. } => {
                    for &i in subtree {
                        if joins(i) {
                            reset.extend(endpoints(dom, i).into_iter().flatten());
                        } else {
                            tied(i, &mut reset);
                        }
                    }
                }
                Change::Destroyed(id) => self.drop_part(*id),
                _ => {}
            }
            for part in reset.drain(..) {
                self.clear(part);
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
        let mut parts = mechanism(dom, part);
        if parts.is_empty() {
            parts.push(part);
        }
        for &p in &parts {
            self.ownership.clear(p);
        }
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
