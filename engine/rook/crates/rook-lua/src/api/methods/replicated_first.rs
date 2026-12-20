//! ReplicatedFirst's loading-screen state (creator-docs ReplicatedFirst).
//!
//! Rook draws no default loading screen; the method records that the
//! caller asked for it to be removed on this DataModel, which the host's
//! view can read. The state is local to each DataModel (a client's call
//! doesn't touch another client or the server) and repeated calls are
//! idempotent.

use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};

fn remove_default_loading_screen(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    with_world(lua, |w| w.default_loading_screen_removed = true);
    Outcome::ret(lua, ())
}

/// CoreScript-only read of the same state (`IsDefaultLoadingGuiRemoved`,
/// RobloxScriptSecurity: game scripts are denied before reaching here).
fn is_default_loading_gui_removed(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let removed = with_world(lua, |w| w.default_loading_screen_removed);
    Outcome::ret(lua, removed)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("ReplicatedFirst", "RemoveDefaultLoadingScreen") => remove_default_loading_screen,
        ("ReplicatedFirst", "IsDefaultLoadingGuiRemoved") => is_default_loading_gui_removed,
        _ => return None,
    })
}
