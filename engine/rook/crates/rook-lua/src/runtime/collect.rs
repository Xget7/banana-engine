//! Collecting destroyed instances at each journal trim (rook-dom's
//! `collect.rs` has the rule): a script's handle holds an instance, as do
//! the few things the runtime keeps for later, and what the runtime keeps
//! about a freed instance goes with it.

use std::cell::Cell;

use mlua::{Lua, Value as LuaValue};

use crate::Runtime;
use crate::api::instance::key_of;
use crate::runtime::ctx::ctx;

const HELD_BEFORE_COLLECTING: usize = 1024;
const TRIMS_PER_CYCLE: usize = 128;
const STEP_BYTES: usize = 2048;
const MOST_STEPS: usize = 128;

#[derive(Debug, Default)]
pub(crate) struct Pacing {
    settled: Cell<usize>,
    cycles_left: Cell<u8>,
}

impl Pacing {
    fn due(&self, held: usize) -> bool {
        self.settled.set(self.settled.get().min(held));
        if self.cycles_left.get() == 0 && held >= self.settled.get() + HELD_BEFORE_COLLECTING {
            self.settled.set(held);
            self.cycles_left.set(2);
        }
        self.cycles_left.get() > 0
    }

    fn step(&self, lua: &Lua) -> mlua::Result<()> {
        let steps = (lua.used_memory() / STEP_BYTES / TRIMS_PER_CYCLE).clamp(1, MOST_STEPS);
        for _ in 0..steps {
            if lua.gc_step()? {
                self.cycles_left.set(self.cycles_left.get() - 1);
                break;
            }
        }
        Ok(())
    }
}

impl Runtime {
    /// Drop the journal's entries before `cursor`, which every reader has
    /// read: free the destroyed instances the last trim announced that
    /// nothing holds yet, then announce the ones nothing holds now.
    /// Returns the freed instances.
    pub fn trim_journal(&self, cursor: u64) -> Vec<rook_dom::InstanceId> {
        let c = ctx(&self.lua);
        let held = self.world().dom.held_destroyed();
        if c.pacing.due(held)
            && let Err(error) = c.pacing.step(&self.lua)
        {
            tracing::warn!("a collection step failed: {error}");
        }
        // A userdata no script can reach leaves the (weak) table when
        // Luau collects it.
        let has_handle = |id| !matches!(c.instances.raw_get(key_of(id)), Ok(LuaValue::Nil));
        let freed = {
            let mut w = self.world_mut();
            // Loggers are detached Objects. No script can call Destroy on one.
            // Descendants keep their ancestor handles reachable in Luau.
            let world = &mut *w;
            world.loggers.retain(|id| {
                if has_handle(*id) {
                    return true;
                }
                if let Err(error) = world.dom.destroy(*id) {
                    tracing::warn!("retiring a logger failed: {error}");
                }
                false
            });
            // Detached page cursors can still be reachable through an
            // ObjectValue or the tree when the Luau handle is collected.
            for &id in world.listings.keys() {
                if !has_handle(id)
                    && world.dom.parent(id).is_none()
                    && world.dom.referrers(id).is_empty()
                    && world.dom.attribute_holders(id).next().is_none()
                    && world.dom.children(id).is_empty()
                    && let Err(error) = world.dom.destroy(id)
                {
                    tracing::warn!("retiring a page cursor failed: {error}");
                }
            }
            // A path may still be observed through a signal after its
            // script handle has disappeared.
            for id in world.navigation.ids() {
                if !has_handle(id)
                    && !world.signals.instance_has_connections(id)
                    && !world.dom.is_destroyed(id)
                    && world.dom.parent(id).is_none()
                    && world.dom.referrers(id).is_empty()
                    && world.dom.attribute_holders(id).next().is_none()
                    && world.dom.children(id).is_empty()
                    && let Err(error) = world.dom.destroy(id)
                {
                    tracing::warn!("retiring a path failed: {error}");
                }
            }
            world.captures.made.retain(|&id| {
                if has_handle(id) || !world.dom.referrers(id).is_empty() {
                    return true;
                }
                if let Err(error) = world.dom.destroy(id) {
                    tracing::warn!("retiring a capture failed: {error}");
                }
                false
            });
            world.navigation.note_changes(&world.dom);
            world.note_audio_graph();
            world.note_functional_tests();
            let kept = w.held();
            let held = |id| kept.contains(&id) || has_handle(id);
            let freed = w.dom.free_collected(held);
            w.dom.journal_mut().trim(cursor);
            w.dom.announce_collectable(held);
            for &id in &freed {
                w.forget(id);
                w.signals.disconnect_instance(id);
            }
            freed
        };
        let mut runtime_props = c.runtime_prop_ids.borrow_mut();
        let props = c.runtime_props.borrow();
        for &id in &freed {
            if runtime_props.remove(&id)
                && let Some(all) = &*props
                && let Err(e) = all.raw_set(key_of(id), LuaValue::Nil)
            {
                tracing::warn!("dropping a freed instance's values failed: {e}");
            }
            if let Err(e) =
                crate::api::methods::instances::bindables::forget_callbacks(&self.lua, id)
            {
                tracing::warn!("dropping a freed instance's callbacks failed: {e}");
            }
            if let Err(e) = (crate::runtime::area::current().freed)(&self.lua, id) {
                tracing::warn!("dropping a freed instance's teleport data failed: {e}");
            }
        }
        freed
    }
}
