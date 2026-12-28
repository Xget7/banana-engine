//! Network ownership: which machine simulates each unanchored mechanism
//! (creator-docs "Network ownership"; docs/behavior/physics/ownership.md).

use std::sync::Arc;

use mlua::Lua;
use rook_dom::InstanceId;
use rook_physics::Authority;
use rook_physics::assembly::{Assembly, Impulse, automatic_mechanism};
use rook_physics::ownership::Claimant;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::api::methods::ret_instance;
use crate::ctx::args::Args;
use crate::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::World;

/// What a client's server made it the owner of, by the client's own ids,
/// which its host keeps up to date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedHere {
    /// Parts of the mechanisms this client simulates besides its own
    /// character: those a script set it as the owner of, and what its
    /// character is joined to.
    pub parts: Vec<InstanceId>,
    /// Whether this client simulates its character: false once a script
    /// gave it to the server or another player, or it rides in a
    /// mechanism another player's client simulates.
    pub character: bool,
}

impl Default for OwnedHere {
    fn default() -> Self {
        Self {
            parts: Vec::new(),
            character: true,
        }
    }
}

/// The characters of players whose clients simulate them.
fn client_characters(w: &World) -> Vec<(InstanceId, InstanceId)> {
    w.client_players
        .iter()
        .filter_map(|&p| Some((p, w.dom.ref_property(p, "Character")?)))
        .collect()
}

#[derive(Debug, Default)]
pub(crate) struct Surveys {
    at: Option<(u64, Vec<InstanceId>)>,
    owners: Option<Arc<Owners>>,
    authority: Option<Authority>,
    owned: FxHashMap<InstanceId, OwnedHere>,
    taken: u64,
}

impl World {
    pub fn owner_surveys(&self) -> u64 {
        self.surveys.taken
    }
}

fn keep_current(w: &mut World) {
    let at = w.physics.ownership_revision(&w.dom).map(|revision| {
        let mut players: Vec<InstanceId> = w.client_players.iter().copied().collect();
        players.sort_unstable();
        (revision, players)
    });
    if at.is_none() || at != w.surveys.at {
        w.surveys = Surveys {
            at,
            taken: w.surveys.taken,
            ..Surveys::default()
        };
    }
}

/// Who simulates what on a server, by a script's setting first and the
/// automatic rule after.
#[derive(Debug)]
struct Owners {
    /// What scripts set, by part.
    set: FxHashMap<InstanceId, rook_physics::ownership::Owner>,
    /// The parts of each client character's mechanism that no script set
    /// an owner for, by player: the character's own, and what it's joined
    /// to. With two characters in one mechanism it is the player's who
    /// joined the game first (Approximation: on Roblox it stays with who
    /// got into the mechanism first, creator-docs "Network ownership").
    joined: Vec<(InstanceId, Vec<InstanceId>)>,
}

impl Owners {
    fn of(w: &mut World) -> Arc<Self> {
        keep_current(w);
        if let Some(owners) = &w.surveys.owners {
            return owners.clone();
        }
        profiling::scope!("Owners::of");
        w.surveys.taken += 1;
        let set: FxHashMap<_, _> = w.physics.network_settings(&w.dom).into_iter().collect();
        let mut taken = FxHashSet::default();
        let mut joined = Vec::new();
        for (player, _) in client_characters(w) {
            let Some(root) = super::dom_queries::character_root(&w.dom, player) else {
                continue;
            };
            if set.contains_key(&root) || taken.contains(&root) {
                continue;
            }
            let mut parts = automatic_mechanism(&w.dom, root);
            parts.retain(|p| !set.contains_key(p));
            taken.extend(parts.iter().copied());
            joined.push((player, parts));
        }
        let owners = Arc::new(Self { set, joined });
        w.surveys.owners = Some(owners.clone());
        owners
    }

    /// The player whose client simulates `part`, which is in an
    /// unanchored assembly.
    fn owner(&self, part: InstanceId) -> Option<InstanceId> {
        match self.set.get(&part) {
            Some(owner) => *owner,
            None => (self.joined.iter())
                .find(|(_, parts)| parts.contains(&part))
                .map(|(player, _)| *player),
        }
    }
}

/// What this DataModel's physics simulates: a server everything but what
/// its clients own, a client only what it owns.
pub fn authority(w: &mut World) -> Authority {
    if w.is_client {
        let own = w
            .dom
            .local_player()
            .and_then(|p| w.dom.ref_property(p, "Character"))
            .filter(|_| w.owned_here.character);
        let mut owned: Vec<InstanceId> = own.into_iter().collect();
        owned.extend(&w.owned_here.parts);
        owned.sort_unstable();
        owned.dedup();
        return Authority::Client(owned);
    }
    let owners = Owners::of(w);
    if let Some(authority) = &w.surveys.authority {
        return authority.clone();
    }
    // A character is its client's unless a script gave it away, whatever
    // it's joined to: one a seat holds still is in no mechanism.
    let mut owned: Vec<InstanceId> = client_characters(w)
        .into_iter()
        .filter(|&(p, _)| {
            super::dom_queries::character_root(&w.dom, p)
                .is_none_or(|root| !owners.set.contains_key(&root))
        })
        .flat_map(|(_, c)| w.dom.children(c).iter().copied())
        .filter(|&child| !w.dom.is_a(child, "Tool"))
        .collect();
    owned.extend(
        (owners.set.iter())
            .filter(|(_, owner)| owner.is_some_and(|p| w.client_players.contains(&p)))
            .map(|(&part, _)| part),
    );
    owned.extend(owners.joined.iter().flat_map(|(_, parts)| parts));
    owned.extend(
        (w.physics.nearby_owners(&w.dom))
            .filter(|(part, _)| !owners.set.contains_key(part))
            .map(|(part, _)| part),
    );
    owned.sort_unstable();
    owned.dedup();
    let authority = Authority::Except(owned);
    w.surveys.authority = Some(authority.clone());
    authority
}

/// What a client simulates, by the server's ids, for its host to send:
/// the parts outside its character that a script set `player` as the
/// owner of or that its character is joined to, sorted, and whether its
/// character is still its own.
pub fn owned_by(w: &mut World, player: InstanceId) -> OwnedHere {
    let owners = Owners::of(w);
    if let Some(owned) = w.surveys.owned.get(&player) {
        return owned.clone();
    }
    w.surveys.taken += 1;
    let root = super::dom_queries::character_root(&w.dom, player);
    let character = root.is_none_or(|root| match owners.set.get(&root) {
        Some(owner) => *owner == Some(player),
        None => {
            owners.owner(root) == Some(player)
                || Assembly::of(&w.dom, root).is_some_and(|a| a.anchored)
        }
    });
    let own = w.dom.ref_property(player, "Character");
    let outside = |p: &InstanceId| own.is_none_or(|c| !w.dom.is_ancestor_of(c, *p));
    let mut parts: Vec<InstanceId> = (owners.set.iter())
        .filter(|&(_, owner)| *owner == Some(player))
        .map(|(&p, _)| p)
        .chain(
            (owners.joined.iter())
                .filter(|(who, _)| *who == player)
                .flat_map(|(_, parts)| parts.iter().copied()),
        )
        .chain(
            (w.physics.nearby_owners(&w.dom))
                .filter(|&(part, who)| who == player && owners.owner(part).is_none())
                .map(|(part, _)| part),
        )
        .filter(outside)
        .collect();
    parts.sort_unstable();
    parts.dedup();
    let owned = OwnedHere { parts, character };
    w.surveys.owned.insert(player, owned.clone());
    owned
}

/// The player whose client simulates `part`'s assembly, if any: none for
/// an anchored one, which the server keeps. A script's setting wins;
/// otherwise the mechanism a character is in is its player's.
pub fn network_owner(w: &mut World, part: InstanceId) -> Option<InstanceId> {
    let asm = Assembly::of(&w.dom, part)?;
    assembly_owner(w, &asm, part)
}

/// [`network_owner`] of `part`, whose assembly `asm` is already found.
pub fn assembly_owner(w: &mut World, asm: &Assembly, part: InstanceId) -> Option<InstanceId> {
    if asm.anchored {
        return None;
    }
    if let Some(owner) = w.physics.network_setting(&w.dom, part) {
        return owner;
    }
    Owners::of(w)
        .owner(part)
        .or_else(|| w.physics.nearby_owner(&w.dom, part))
}

pub fn assign_nearby_owners(w: &mut World, now: f64) {
    let players: Vec<Claimant> = (w.client_players.iter())
        .map(|&player| {
            let character = w.dom.ref_property(player, "Character");
            let at = super::dom_queries::character_root(&w.dom, player)
                .and_then(|root| w.dom.cframe_property(root, "CFrame"))
                .map(|cf| cf.position);
            Claimant {
                player,
                character,
                at,
                holds: w.client_holds.get(&player).cloned(),
            }
        })
        .collect();
    w.physics.assign_nearby_owners(&w.dom, now, &players);
}

/// The errors Roblox raises for the ownership API, in its order
/// (measured): only in Workspace, only on the server, never for an
/// anchored assembly.
fn check(w: &World, part: InstanceId) -> Result<(), String> {
    let in_workspace = w
        .dom
        .find_service("Workspace")
        .is_some_and(|ws| w.dom.is_ancestor_of(ws, part));
    if !in_workspace {
        return Err(
            "Can only call Network Ownership API on a part that is descendent of Workspace".into(),
        );
    }
    if w.is_client {
        return Err("Network Ownership API can only be called from the Server.".into());
    }
    if Assembly::of(&w.dom, part).is_some_and(|a| a.anchored) {
        return Err("Network Ownership API cannot be called on Anchored parts or parts welded to Anchored parts.".into());
    }
    Ok(())
}

fn checked(lua: &Lua, part: InstanceId) -> ApiResult<()> {
    with_world(lua, |w| check(w, part)).map_err(ScriptError)
}

/// `BasePart:GetNetworkOwner()`: the player whose client simulates the
/// part, or nil for the server (measured: a character's parts answer its
/// player).
pub fn get_network_owner(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    checked(lua, this)?;
    let owner = with_world(lua, |w| network_owner(w, this));
    ret_instance(lua, owner)
}

/// `BasePart:GetNetworkOwnershipAuto()`: whether the engine picks the
/// owner, true until a script sets one (measured).
pub fn get_network_ownership_auto(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    checked(lua, this)?;
    let auto = with_world(lua, |w| w.physics.network_setting(&w.dom, this).is_none());
    Outcome::ret(lua, auto)
}

/// `BasePart:SetNetworkOwner(player)`: that player's client simulates the
/// part's whole assembly. Nil, a missing argument or any other Instance
/// gives it to the server (measured).
pub fn set_network_owner(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let player = a.opt_instance(0)?;
    checked(lua, this)?;
    with_world(lua, |w| {
        let owner = player.filter(|&p| w.dom.is_a(p, "Player"));
        w.physics.set_network_owner(&w.dom, this, Some(owner));
    });
    Outcome::ret(lua, ())
}

/// `BasePart:SetNetworkOwnershipAuto()`: the engine picks the owner again.
pub fn set_network_ownership_auto(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    checked(lua, this)?;
    with_world(lua, |w| w.physics.set_network_owner(&w.dom, this, None));
    Outcome::ret(lua, ())
}

/// `BasePart:CanSetNetworkOwnership()`: true, or false and the message
/// the other methods would raise (measured).
pub fn can_set_network_ownership(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    match with_world(lua, |w| check(w, this)) {
        Ok(()) => Outcome::ret(lua, true),
        Err(message) => Outcome::ret(lua, (false, message)),
    }
}

pub fn impulse(lua: &Lua, this: InstanceId, value: Impulse) -> ApiResult<Outcome> {
    with_world(lua, |w| {
        w.physics.note_server_write(&w.dom, this);
        let authority = authority(w);
        w.physics.set_authority(&w.dom, authority);
        w.physics.apply_impulse(&mut w.dom, this, value);
    });
    Outcome::ret(lua, ())
}
