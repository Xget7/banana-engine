//! Dressing a character in what its look wears: every asset is fetched as
//! a published model through the engine's content loader (as
//! `InsertService:LoadAsset` is), and once all have come or failed they go
//! on together, in a fixed order, and `CharacterAppearanceLoaded` fires
//! (docs/behavior/characters/looks.md#loading).

use crate::characters_area::AT;
use mlua::{Lua, Thread, Value as LuaValue};
use rook_content::FailureKind;
use rook_dom::{Dom, DomError, InstanceId};
use rustc_hash::{FxHashMap, FxHashSet};

use super::accessory_rules::AccessoryRules;
use super::avatar_rules::Applied;
use super::wearing::{self, PutOn};
use super::worn::Slot;
use crate::MessageType;
use crate::api::instance::push_instance;
use crate::api::methods::content::assets::AssetModel;
use crate::runtime::ctx::with_world;
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::World;

#[derive(Debug, Default)]
pub(crate) struct Looks {
    dressings: FxHashMap<u64, Dressing>,
    /// Client provenance is distinct from network ownership. A client may
    /// simulate a server character but may not apply avatar rules to it.
    pub(crate) client_humanoids: FxHashSet<InstanceId>,
    pub(crate) retired: FxHashMap<InstanceId, InstanceId>,
    pub(super) colliders: FxHashMap<InstanceId, super::avatar_rules::Applied>,
    pub(super) death_rules: FxHashMap<InstanceId, super::avatar_rules::DeathRules>,
    next: u64,
    pub(super) accessory_scales: FxHashMap<InstanceId, f32>,
    /// What each character wears from a description, by the instances put
    /// on: so a new description takes off only what it changes.
    pub(super) put_on: FxHashMap<InstanceId, Vec<(Slot, i64, InstanceId)>>,
    /// Characters whose look has all been put on
    /// (`Player:HasAppearanceLoaded`).
    pub(super) loaded: FxHashSet<InstanceId>,
    /// Instances that nested descriptions of an applied HumanoidDescription
    /// put on, by the applied description child.
    pub(super) applied_children: FxHashMap<InstanceId, InstanceId>,
    /// Looks put on since the clients were last told, kept on a server
    /// that has clients.
    finished: Vec<Dressed>,
}

/// A look that has all been put on, as a server tells its clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dressed {
    pub character: InstanceId,
    /// The player whose `CharacterAppearanceLoaded` it fires: a spawn's
    /// look, not one a script's `ApplyDescription` put on.
    pub player: Option<InstanceId>,
}

#[derive(Debug)]
struct Dressing {
    character: InstanceId,
    /// The player whose `CharacterAppearanceLoaded` fires when it's done:
    /// a spawn's, not a script's `ApplyDescription`.
    player: Option<InstanceId>,
    left: usize,
    arrived: Vec<(Slot, i64, AssetModel)>,
    /// The thread waiting in `ApplyDescription`.
    thread: Option<Thread>,
    described: Option<InstanceId>,
    rules: Option<AccessoryRules>,
}

impl Looks {
    /// Whether a character is still waiting for assets to put on.
    pub(crate) fn loading(&self) -> bool {
        !self.dressings.is_empty()
    }

    /// A character went: whatever it waited for is put on nothing.
    pub(crate) fn forget(&mut self, character: InstanceId) {
        self.client_humanoids.remove(&character);
        self.retired.retain(|_, retired| *retired != character);
        self.colliders.remove(&character);
        self.death_rules.remove(&character);
        self.put_on.remove(&character);
        self.loaded.remove(&character);
        self.finished.retain(|d| d.character != character);
        self.applied_children
            .retain(|child, instance| *child != character && *instance != character);
    }

    /// The looks put on since the last call, for the clients to hear of.
    pub(crate) fn take_finished(&mut self) -> Vec<Dressed> {
        std::mem::take(&mut self.finished)
    }

    /// The characters whose look is all on, as a joining client finds
    /// them.
    pub(crate) fn loaded(&self) -> Vec<InstanceId> {
        let mut loaded: Vec<InstanceId> = self.loaded.iter().copied().collect();
        loaded.sort_unstable();
        loaded
    }
}

/// On a client: the server put a look on, and it has replicated here.
/// The character counts as loaded and its player, if the look came with
/// its spawn, hears `CharacterAppearanceLoaded`.
pub(crate) fn replicated(lua: &Lua, dressed: Dressed) {
    with_world(lua, |w| w.area[AT].looks.loaded.insert(dressed.character));
    if let Some(player) = dressed.player
        && let Ok(ud) = push_instance(lua, dressed.character)
    {
        fire(
            lua,
            &SignalKey::event(player, "CharacterAppearanceLoaded"),
            &[LuaValue::UserData(ud)],
        );
    }
}

/// Fetch `assets` and put them on `character`; with nothing to fetch it's
/// done at once. `player` hears `CharacterAppearanceLoaded`; `thread`,
/// which yields unless it's done at once, is resumed (with nothing) when
/// it's done. Returns whether it's done.
pub(crate) fn start(
    lua: &Lua,
    character: InstanceId,
    player: Option<InstanceId>,
    assets: Vec<(Slot, i64)>,
    thread: Option<Thread>,
    described: Option<InstanceId>,
) -> bool {
    start_with(lua, character, player, assets, thread, described, None)
}

pub(super) fn start_with(
    lua: &Lua,
    character: InstanceId,
    player: Option<InstanceId>,
    assets: Vec<(Slot, i64)>,
    thread: Option<Thread>,
    described: Option<InstanceId>,
    rules: Option<AccessoryRules>,
) -> bool {
    let dressing = Dressing {
        character,
        player,
        left: assets.len(),
        arrived: Vec::new(),
        thread,
        described,
        rules,
    };
    if assets.is_empty() {
        finish(
            lua,
            Dressing {
                thread: None,
                ..dressing
            },
        );
        return true;
    }
    with_world(lua, |w| {
        w.area[AT].looks.next += 1;
        let id = w.area[AT].looks.next;
        w.area[AT].looks.loaded.remove(&character);
        for (slot, asset) in assets {
            w.assets.queue_look(asset, id, slot);
        }
        w.area[AT].looks.dressings.insert(id, dressing);
    });
    false
}

/// One of a dressing's assets came, or failed.
pub(crate) fn arrived(lua: &Lua, dressing: u64, slot: Slot, asset: i64, result: AssetModel) {
    let done = with_world(lua, |w| {
        let Some(d) = w.area[AT].looks.dressings.get_mut(&dressing) else {
            if let Ok(model) = result {
                _ = w.dom.destroy(model);
            }
            return None;
        };
        d.arrived.push((slot, asset, result));
        d.left -= 1;
        if d.left > 0 {
            return None;
        }
        w.area[AT].looks.dressings.remove(&dressing)
    });
    if let Some(d) = done {
        finish(lua, d);
    }
}

/// The order assets go on: the body's parts first, as clothes and
/// accessories sit on them, then the head, clothes, face and accessories
/// (Inference: Roblox's order isn't documented; this one gives the same
/// result whatever order the downloads finish in).
fn order(slot: Slot) -> (u8, Slot) {
    let rank = match slot {
        Slot::Single(i) if i >= 5 => 0,
        Slot::HEAD => 1,
        Slot::Single(i) if i <= 2 => 2,
        Slot::FACE => 3,
        _ => 4,
    };
    (rank, slot)
}

fn why(kind: FailureKind) -> &'static str {
    match kind {
        FailureKind::Forbidden => "not authorized",
        FailureKind::NotFound => "not found",
        _ => "didn't download",
    }
}

fn warn(lua: &Lua, name: &str, result: Result<(), DomError>) {
    if let Err(e) = result {
        with_world(lua, |w| {
            w.push_log(
                MessageType::Warning,
                format!("{name}'s avatar rules didn't apply: {e}"),
            );
        });
    }
}

fn settle(
    lua: &Lua,
    character: InstanceId,
    change: impl FnOnce(&mut World, &mut Applied) -> Result<(), DomError>,
) {
    let result = with_world(lua, |w| {
        let Some(humanoid) = w.dom.find_first_child_of_class(character, "Humanoid") else {
            return Ok(());
        };
        let Some(mut applied) = w.area[AT].looks.colliders.remove(&humanoid) else {
            return Ok(());
        };
        let result = change(w, &mut applied);
        w.area[AT].looks.colliders.insert(humanoid, applied);
        result
    });
    if result.is_err() {
        let name = with_world(lua, |w| w.dom.name(character).to_owned());
        warn(lua, &name, result);
    }
}

fn is_a_players_character(dom: &Dom, character: InstanceId) -> bool {
    dom.find_service("Players").is_some_and(|players| {
        (dom.children(players).iter()).any(|&p| dom.ref_property(p, "Character") == Some(character))
    })
}

/// Put on everything that came, log one line for each asset that didn't,
/// then tell whoever waits.
fn finish(lua: &Lua, mut d: Dressing) {
    d.arrived.sort_by_key(|&(slot, id, _)| (order(slot), id));
    let start = with_world(lua, |w| w.dom.journal().end());
    let alive = with_world(lua, |w| {
        let dom = &w.dom;
        !dom.is_destroyed(d.character)
            && (dom.parent(d.character).is_some() || is_a_players_character(dom, d.character))
    });
    let name = with_world(lua, |w| w.dom.name(d.character).to_owned());
    if alive {
        settle(lua, d.character, |w, applied| applied.release(&mut w.dom));
    }
    for (slot, id, result) in d.arrived.drain(..) {
        let model = match result {
            Ok(model) => model,
            Err(kind) => {
                if alive {
                    with_world(lua, |w| {
                        w.push_log(
                            MessageType::Warning,
                            format!(
                                "{name}'s {} asset {id} {}: it keeps the plain look there",
                                slot.property(),
                                why(kind)
                            ),
                        )
                    });
                }
                continue;
            }
        };
        with_world(lua, |w| {
            let put = if alive {
                wearing::put_on(&mut w.dom, d.character, slot, model)
            } else {
                Ok(PutOn::Unusable)
            };
            _ = w.dom.destroy(model);
            match put {
                Ok(PutOn::Done(on)) => {
                    let worn = w.area[AT].looks.put_on.entry(d.character).or_default();
                    worn.extend(on.into_iter().map(|i| (slot, id, i)));
                }
                Ok(PutOn::Unusable) if alive => w.push_log(
                    MessageType::Warning,
                    format!(
                        "{name}'s {} asset {id} holds nothing to wear there",
                        slot.property()
                    ),
                ),
                Err(e) if alive => w.push_log(
                    MessageType::Warning,
                    format!("{name}'s {} asset {id} didn't go on: {e}", slot.property()),
                ),
                Ok(PutOn::Unusable) | Err(_) => {}
            }
        });
    }
    if alive {
        if let Some(rules) = d.rules {
            let enforced = with_world(lua, |w| rules.enforce(w, d.character));
            warn(lua, &name, enforced);
        }
        settle(lua, d.character, |w, applied| {
            applied.cover(&mut w.dom, d.character)
        });
    }
    crate::runtime::threads::dispatch(lua, start);
    with_world(lua, |w| {
        if alive {
            w.area[AT].looks.loaded.insert(d.character);
            if !w.client_players.is_empty() {
                w.area[AT].looks.finished.push(Dressed {
                    character: d.character,
                    player: d.player,
                });
            }
        }
    });
    if let Some(player) = d.player
        && alive
        && let Ok(ud) = push_instance(lua, d.character)
    {
        fire(
            lua,
            &SignalKey::event(player, "CharacterAppearanceLoaded"),
            &[LuaValue::UserData(ud)],
        );
    }
    let applied = d.described.filter(|_| alive).and_then(|humanoid| {
        with_world(lua, |w| {
            w.dom
                .find_first_child_of_class(humanoid, "HumanoidDescription")
                .map(|applied| (humanoid, applied))
        })
    });
    if let Some((humanoid, applied)) = applied
        && let Ok(ud) = push_instance(lua, applied)
    {
        fire(
            lua,
            &SignalKey::event(humanoid, "ApplyDescriptionFinished"),
            &[LuaValue::UserData(ud)],
        );
    }
    if let Some(thread) = d.thread {
        crate::runtime::threads::resume(lua, &thread, ());
    }
}
