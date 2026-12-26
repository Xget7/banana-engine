//! Legacy BodyMover force readers, which read zero whatever the mover pushes
//! with (docs/behavior/physics/movers.md).

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Vector3;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::vector3_to_lua;
use crate::runtime::ctx::{ApiResult, Outcome};

fn zero_force(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, vector3_to_lua(Vector3(glam::Vec3::ZERO)))
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("BodyPosition" | "BodyVelocity", "GetLastForce" | "lastForce") => zero_force,
        _ => return None,
    })
}
