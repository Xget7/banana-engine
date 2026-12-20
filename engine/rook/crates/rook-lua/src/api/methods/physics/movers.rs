//! Legacy BodyMover force readers (BE-149, BE-150).

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Vector3;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::vector3_to_lua;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};

fn last_force(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let force = with_world(lua, |w| w.physics.mover_last_force(this));
    Outcome::ret(lua, vector3_to_lua(Vector3(force)))
}

/// Creator Hub documents BodyVelocity:GetLastForce as not implemented:
/// it always returns the zero vector.
fn zero_force(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, vector3_to_lua(Vector3(glam::Vec3::ZERO)))
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("BodyPosition", "GetLastForce" | "lastForce") | ("BodyVelocity", "lastForce") => {
            last_force
        }
        ("BodyVelocity", "GetLastForce") => zero_force,
        _ => return None,
    })
}
