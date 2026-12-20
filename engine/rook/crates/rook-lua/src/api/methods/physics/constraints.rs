//! Constraint's deprecated debug applied force and torque accessors
//! (BE-160). The physics side reads the last step's impulse joint rows.

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Vector3;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::{Args, number_of, type_name};
use crate::runtime::ctx::convert::vector3_to_lua;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

fn body_id(a: &Args) -> ApiResult<i64> {
    if a.get(0).is_nil() {
        return Err(a.missing(0));
    }
    let v = a.get(0);
    number_of(v)
        .filter(|n| n.is_finite())
        .map(|n| n.trunc() as i64)
        .ok_or_else(|| ScriptError(format!("Unable to cast {} to int64", type_name(v))))
}

fn debug_applied(lua: &Lua, this: InstanceId, a: &Args, torque: bool) -> ApiResult<Outcome> {
    let body = body_id(a)?;
    let (force, torque_value) = with_world(lua, |w| {
        w.physics.sync(&mut w.dom);
        w.physics.constraint_debug(this, body)
    });
    let value = if torque { torque_value } else { force };
    Outcome::ret(lua, vector3_to_lua(Vector3(value)))
}

fn get_debug_applied_force(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    debug_applied(lua, this, a, false)
}

fn get_debug_applied_torque(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    debug_applied(lua, this, a, true)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Constraint", "GetDebugAppliedForce") => get_debug_applied_force,
        ("Constraint", "GetDebugAppliedTorque") => get_debug_applied_torque,
        _ => return None,
    })
}
