use crate::characters_area::AT;
use mlua::Lua;
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::World;

#[derive(Debug, Default)]
pub(crate) struct Focuses {
    added: FxHashMap<InstanceId, Vec<InstanceId>>,
}

impl Focuses {
    fn add(&mut self, player: InstanceId, part: InstanceId) {
        let list = self.added.entry(player).or_default();
        if !list.contains(&part) {
            list.push(part);
        }
    }

    fn remove(&mut self, player: InstanceId, part: InstanceId) {
        let Some(list) = self.added.get_mut(&player) else {
            return;
        };
        let before = list.len();
        list.retain(|p| *p != part);
        if list.len() != before && list.is_empty() {
            self.added.remove(&player);
        }
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.added.remove(&id);
        self.added.retain(|_, list| {
            list.retain(|p| *p != id);
            !list.is_empty()
        });
    }

    fn of(&self, player: InstanceId) -> Vec<InstanceId> {
        self.added.get(&player).cloned().unwrap_or_default()
    }
}

fn focus_part(lua: &Lua, this: InstanceId, a: &Args, adding: bool) -> ApiResult<Outcome> {
    let part = a
        .object_of(lua, 0, "BasePart")?
        .ok_or_else(|| ScriptError("Invalid replication focus".into()))?;
    with_world(lua, |w| -> Result<(), ScriptError> {
        let streaming = w
            .dom
            .find_service("Workspace")
            .and_then(|ws| w.dom.bool_property(ws, "StreamingEnabled"))
            .unwrap_or(false);
        if !streaming {
            let method = if adding {
                "AddReplicationFocus"
            } else {
                "RemoveReplicationFocus"
            };
            return Err(ScriptError(format!(
                "Workspace.StreamingEnabled is false, cannot {method}"
            )));
        }
        if w.is_client {
            return Ok(());
        }
        if w.dom.is_destroyed(this) || w.dom.parent(this).is_none() {
            return Ok(());
        }
        if w.dom.is_destroyed(part) {
            return Ok(());
        }
        if adding {
            w.area[AT].player_focus.add(this, part);
        } else {
            w.area[AT].player_focus.remove(this, part);
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

pub(super) fn add_replication_focus(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    focus_part(lua, this, a, true)
}

pub(super) fn remove_replication_focus(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    focus_part(lua, this, a, false)
}

impl World {
    pub fn replication_foci(&self, player: InstanceId) -> Vec<InstanceId> {
        self.area[AT].player_focus.of(player)
    }
}
