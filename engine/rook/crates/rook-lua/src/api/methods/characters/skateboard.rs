//! SkateboardPlatform's movement method (creator-docs
//! SkateboardPlatform:ApplySpecificImpulse).

use mlua::Lua;
use rook_dom::InstanceId;
use rook_physics::assembly;

use crate::api::methods::mutate;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};

/// `SkateboardPlatform:ApplySpecificImpulse(impulseWorld)`: adds the
/// impulse to the platform's deprecated `BasePart.Velocity`, which is the
/// assembly's velocity at the platform (creator-docs). It is a direct
/// velocity write, not a mass-scaled physics impulse, and works on server
/// and client. Non-finite results follow the Velocity setter (Observed for
/// the setter). Measured: an anchored platform keeps its velocity.
pub(super) fn apply_specific_impulse(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let impulse = a.vector3(0)?.0;
    mutate(lua, |w| {
        if w.dom.bool_property(this, "Anchored") == Some(true) {
            return Ok(());
        }
        let current = assembly::part_velocity(&w.dom, &w.physics, this);
        let sum = current + impulse;
        let next = if sum.is_finite() {
            sum
        } else {
            glam::Vec3::ZERO
        };
        assembly::set_velocity(&mut w.dom, this, "AssemblyLinearVelocity", next)
    })?;
    Outcome::ret(lua, ())
}
