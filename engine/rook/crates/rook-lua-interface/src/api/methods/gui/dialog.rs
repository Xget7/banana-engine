//! Legacy Dialog conversations: `GetCurrentPlayers` returns the live
//! players engaged in a dialog, updated by CoreScripts through
//! `SetPlayerIsUsing` and `SignalDialogChoiceSelected`
//! (docs/behavior/gui/dialogs.md).

use crate::interface_area::INTERFACE;
use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::api::instance::push_instance;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::{dispatch, fire};

/// Per Dialog: the players currently using it, in engagement order.
#[derive(Debug, Default)]
pub(crate) struct Dialogs {
    players: FxHashMap<InstanceId, Vec<InstanceId>>,
}

impl Dialogs {
    pub(crate) fn get(&self, dialog: InstanceId) -> &[InstanceId] {
        self.players.get(&dialog).map_or(&[], Vec::as_slice)
    }

    /// Mark `player` as using (or done with) `dialog`. In SinglePlayer mode
    /// a second player is ignored while the first is engaged. Returns
    /// whether `InUse` changed.
    pub(crate) fn set(
        &mut self,
        dialog: InstanceId,
        player: InstanceId,
        using: bool,
        single_player: bool,
    ) -> bool {
        let before = self
            .players
            .get(&dialog)
            .is_some_and(|list| !list.is_empty());
        if using {
            let list = self.players.entry(dialog).or_default();
            if single_player && !list.is_empty() && list[0] != player {
                // Another player already has the single-player conversation.
            } else if !list.contains(&player) {
                list.push(player);
            }
        } else if let Some(list) = self.players.get_mut(&dialog) {
            list.retain(|&p| p != player);
            if list.is_empty() {
                self.players.remove(&dialog);
            }
        }
        let after = self
            .players
            .get(&dialog)
            .is_some_and(|list| !list.is_empty());
        before != after
    }

    /// Drop what is kept about `id`: a Dialog's users, or a player in any
    /// dialog (returning the dialogs whose `InUse` became false).
    pub(crate) fn forget(&mut self, id: InstanceId) -> Vec<InstanceId> {
        self.players.remove(&id);
        let mut emptied = Vec::new();
        self.players.retain(|&dialog, list| {
            if list.contains(&id) {
                list.retain(|&p| p != id);
                if list.is_empty() {
                    emptied.push(dialog);
                    return false;
                }
            }
            true
        });
        emptied
    }
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Dialog", "GetCurrentPlayers") => get_current_players,
        ("Dialog", "SetPlayerIsUsing") => set_player_is_using,
        ("Dialog", "SignalDialogChoiceSelected") => signal_dialog_choice_selected,
        _ => return None,
    })
}

fn get_current_players(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let players: Vec<InstanceId> = with_world(lua, |w| {
        w.area[INTERFACE]
            .dialogs
            .get(this)
            .iter()
            .copied()
            .filter(|&p| w.dom.is_a(p, "Player") && !w.dom.is_destroyed(p))
            .collect()
    });
    crate::api::methods::ret_instances(lua, &players)
}

fn set_player_is_using(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let player = a.instance(0)?;
    let using = a.bool_or(1, false)?;
    let live = with_world(lua, |w| {
        w.dom.is_a(player, "Player") && !w.dom.is_destroyed(player)
    });
    if !live {
        return Err(ScriptError("SetPlayerIsUsing expects a Player".into()));
    }
    let start = with_world(lua, |w| w.dom.journal().end());
    with_world(lua, |w| {
        let single = w.dom.enum_item_property(this, "BehaviorType") == Some("SinglePlayer");
        if w.area[INTERFACE].dialogs.set(this, player, using, single) {
            let in_use = !w.area[INTERFACE].dialogs.get(this).is_empty();
            let _ = w
                .dom
                .set_property_by_name(this, "InUse", Value::Bool(in_use));
        }
    });
    dispatch(lua, start);
    Outcome::ret(lua, ())
}

fn signal_dialog_choice_selected(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let player = a.instance(0)?;
    let choice = a.instance(1)?;
    let (valid, client) = with_world(lua, |w| {
        (
            w.dom.is_a(player, "Player")
                && !w.dom.is_destroyed(player)
                && w.dom.is_a(choice, "DialogChoice")
                && !w.dom.is_destroyed(choice),
            w.is_client,
        )
    });
    if !valid {
        return Err(ScriptError(
            "SignalDialogChoiceSelected expects a Player and DialogChoice".into(),
        ));
    }
    if client {
        let args = [
            LuaValue::UserData(push_instance(lua, player)?),
            LuaValue::UserData(push_instance(lua, choice)?),
        ];
        fire(lua, &SignalKey::event(this, "DialogChoiceSelected"), &args);
    }
    Outcome::ret(lua, ())
}
