//! JointsService's deprecated join-after-move surface preview and creation
//! (BE-202).
//!
//! Creator Hub documents only the argument and effect summaries. Rook keeps
//! the assigned PVInstances per DataModel, computes the permissible
//! surface joints between them with the same face rules as `MakeJoints`,
//! creates those joints on `CreateJoinAfterMoveJoints` from the command bar
//! or compiled Roblox code, and removes the ones it created on
//! `ClearJoinAfterMoveJoints`. Rook has no editor overlay for
//! `ShowPermissibleJoints`; the computed pair list is what
//! `CreateJoinAfterMoveJoints` consumes. Ordinary game scripts validate
//! arguments and treat the methods as no-ops, matching Studio Play.

use mlua::Lua;
use rook_dom::{DomError, InstanceId};

use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::world::World;
use crate::space_area::SPACE;

#[derive(Debug, Default)]
pub(crate) struct State {
    target: Option<InstanceId>,
    instance: Option<InstanceId>,
    visible: bool,
    permissible: Vec<(InstanceId, InstanceId)>,
    created: Vec<InstanceId>,
}

impl State {
    pub(crate) fn forget(&mut self, id: InstanceId) {
        if self.target == Some(id) {
            self.target = None;
            self.visible = false;
            self.permissible.clear();
        }
        if self.instance == Some(id) {
            self.instance = None;
            self.visible = false;
            self.permissible.clear();
        }
        self.created.retain(|&j| j != id);
    }
}

fn editor(lua: &Lua) -> bool {
    crate::api::methods::script_context::may_use_capability(lua)
}

fn live(w: &World, id: Option<InstanceId>) -> Option<InstanceId> {
    let id = id?;
    (w.dom.get(id).is_some() && !w.dom.is_destroyed(id)).then_some(id)
}

/// Parts of a PVInstance argument: itself when it is a BasePart, else its
/// BasePart descendants.
fn parts_of(w: &World, id: InstanceId) -> Vec<InstanceId> {
    if w.dom.is_a(id, "BasePart") {
        return vec![id];
    }
    w.dom
        .descendants(id)
        .into_iter()
        .filter(|&d| w.dom.is_a(d, "BasePart"))
        .collect()
}

fn permissible_between(
    w: &World,
    target: InstanceId,
    instance: InstanceId,
) -> Vec<(InstanceId, InstanceId)> {
    rook_physics::joints::surfaces::permissible_pairs(
        &w.dom,
        &parts_of(w, target),
        &parts_of(w, instance),
    )
}

fn set_target(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let value = a.object(0)?;
    if !editor(lua) {
        return Outcome::ret(lua, ());
    }
    with_world(lua, |w| {
        let live_value = live(w, value);
        w.area[SPACE].joints_service.target = live_value;
        w.area[SPACE].joints_service.visible = false;
        w.area[SPACE].joints_service.permissible.clear();
    });
    Outcome::ret(lua, ())
}

fn set_instance(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let value = a.object(0)?;
    if !editor(lua) {
        return Outcome::ret(lua, ());
    }
    with_world(lua, |w| {
        let live_value = live(w, value);
        w.area[SPACE].joints_service.instance = live_value;
        w.area[SPACE].joints_service.visible = false;
        w.area[SPACE].joints_service.permissible.clear();
    });
    Outcome::ret(lua, ())
}

fn show_permissible(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if !editor(lua) {
        return Outcome::ret(lua, ());
    }
    with_world(lua, |w| {
        let target = live(w, w.area[SPACE].joints_service.target);
        let instance = live(w, w.area[SPACE].joints_service.instance);
        let pairs = match (target, instance) {
            (Some(t), Some(i)) => permissible_between(w, t, i),
            _ => Vec::new(),
        };
        w.area[SPACE].joints_service.visible = target.is_some() && instance.is_some();
        w.area[SPACE].joints_service.permissible = pairs;
    });
    Outcome::ret(lua, ())
}

fn create_after_move(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if !editor(lua) {
        return Outcome::ret(lua, ());
    }
    mutate(lua, |w| {
        let old = std::mem::take(&mut w.area[SPACE].joints_service.created);
        for joint in old {
            if w.dom.get(joint).is_some() && !w.dom.is_destroyed(joint) {
                w.dom.destroy(joint)?;
            }
        }
        let target = live(w, w.area[SPACE].joints_service.target);
        let instance = live(w, w.area[SPACE].joints_service.instance);
        let (Some(t), Some(i)) = (target, instance) else {
            w.area[SPACE].joints_service.permissible.clear();
            return Ok::<(), DomError>(());
        };
        let pairs = if w.area[SPACE].joints_service.visible {
            w.area[SPACE].joints_service.permissible.clone()
        } else {
            permissible_between(w, t, i)
        };
        let created = rook_physics::joints::surfaces::join_pairs(&mut w.dom, &pairs)?;
        w.area[SPACE].joints_service.permissible = pairs;
        w.area[SPACE].joints_service.created = created;
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn clear_after_move(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if !editor(lua) {
        return Outcome::ret(lua, ());
    }
    mutate(lua, |w| {
        let old = std::mem::take(&mut w.area[SPACE].joints_service.created);
        for joint in old {
            if w.dom.get(joint).is_some() && !w.dom.is_destroyed(joint) {
                w.dom.destroy(joint)?;
            }
        }
        w.area[SPACE].joints_service.visible = false;
        w.area[SPACE].joints_service.permissible.clear();
        Ok::<(), DomError>(())
    })?;
    Outcome::ret(lua, ())
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("JointsService", "ClearJoinAfterMoveJoints") => clear_after_move,
        ("JointsService", "CreateJoinAfterMoveJoints") => create_after_move,
        ("JointsService", "SetJoinAfterMoveInstance") => set_instance,
        ("JointsService", "SetJoinAfterMoveTarget") => set_target,
        ("JointsService", "ShowPermissibleJoints") => show_permissible,
        _ => return None,
    })
}
