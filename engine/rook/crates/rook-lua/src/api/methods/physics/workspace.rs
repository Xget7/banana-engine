//! Workspace physics status and outsider joints (BE-111).
//!
//! `GetNumAwakeParts`, `GetPhysicsThrottling` and `GetRealPhysicsFPS` read
//! physics' status; `JoinToOutsiders` and `UnjoinFromOutsiders` join or
//! break joints between selected parts and parts outside the selection.
//! The Creator Hub documents their contracts; Studio comparison for the
//! exact sleep and throttle readings is still open.

use mlua::Lua;
use rook_dom::InstanceId;
use rook_physics::joints;
use rustc_hash::FxHashSet;

use super::models::parts_of;
use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::world::World;

fn awake_parts(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let count = with_world(lua, |w| {
        w.physics.sync(&mut w.dom);
        w.physics.awake_parts()
    });
    Outcome::ret(lua, count as i32)
}

/// Rook never throttles physics: it always advances the time a frame
/// gives it, so the documented idle value 0 is reported.
fn physics_throttling(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, 0_i32)
}

fn real_physics_fps(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, with_world(lua, |w| w.physics.real_physics_fps()))
}

/// The parts in `ids` and their descendants, in order.
fn parts_in(w: &World, ids: &[InstanceId]) -> Vec<InstanceId> {
    let mut parts = Vec::new();
    for &id in ids {
        if w.dom.is_a(id, "BasePart") {
            parts.push(id);
        }
        parts.extend(parts_of(w, id));
    }
    parts
}

/// `Workspace:JoinToOutsiders(objects, jointType)`: each selected part
/// joins touching Workspace parts outside the selection; two selected
/// parts never join each other. `All` (0) and `Surface` (1) behave the
/// same; `None` (2) creates nothing.
fn join_to_outsiders(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let objects = a.instances(0)?;
    let mode = a.enum_value(lua, 1, "JointCreationMode")?;
    if mode == 2 {
        return Outcome::ret(lua, ());
    }
    mutate(lua, |w| {
        let parts = parts_in(w, &objects);
        w.physics.join_to_outsiders(&mut w.dom, &parts)
    })?;
    Outcome::ret(lua, ())
}

/// `Workspace:UnjoinFromOutsiders(objects)`: breaks every active joint
/// between a selected part and a part outside the selection, keeping
/// joints whose two parts are both selected.
fn unjoin_from_outsiders(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let objects = a.instances(0)?;
    mutate(lua, |w| {
        let parts = parts_in(w, &objects);
        let selected: FxHashSet<InstanceId> = parts.iter().copied().collect();
        let mut destroyed = FxHashSet::default();
        for part in parts {
            for j in joints::part_joints(&w.dom, part) {
                if selected.contains(&j.part0) && selected.contains(&j.part1) {
                    continue;
                }
                if destroyed.insert(j.id) {
                    w.dom.destroy(j.id)?;
                }
            }
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Workspace", "GetNumAwakeParts") => awake_parts,
        ("Workspace", "GetPhysicsThrottling") => physics_throttling,
        ("Workspace", "GetRealPhysicsFPS") => real_physics_fps,
        ("Workspace", "JoinToOutsiders") => join_to_outsiders,
        ("Workspace", "UnjoinFromOutsiders") => unjoin_from_outsiders,
        _ => return None,
    })
}
