//! SkateboardPlatform's movement method (creator-docs
//! SkateboardPlatform:ApplySpecificImpulse).

use mlua::Lua;
use rook_dom::InstanceId;
use rook_physics::assembly::Impulse;

use crate::api::methods::physics::assemblies::impulse;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};

/// `SkateboardPlatform:ApplySpecificImpulse(impulseWorld)`: adds the vector
/// to the assembly's velocity at the next physics step. Measured: neither
/// `Velocity` nor `AssemblyLinearVelocity` changes at once.
pub(super) fn apply_specific_impulse(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let added = a.vector3(0)?.0;
    impulse(lua, this, Impulse::Speed(added))
}
