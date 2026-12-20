//! `MeshPart:ApplyMesh` (BE-115): copies a source MeshPart's mesh, texture,
//! fidelities, mesh size and saved collision geometry onto another MeshPart.
//! The Creator Hub lists the properties copied; the exact error wording for
//! a non-MeshPart source is not documented and uses the engine's usual
//! object-cast message.

use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError};

#[allow(
    clippy::disallowed_methods,
    reason = "ApplyMesh copies the source MeshPart's raw property Values, including Content, BinaryString/SharedString geometry and enums, onto the receiver"
)]
fn apply_mesh(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(source) = a.object_of(lua, 0, "MeshPart")? else {
        return Err(ScriptError("Unable to cast value to Object".into()));
    };
    mutate(lua, |w| {
        // The canonical Content properties update the read-only legacy
        // views (MeshId, TextureID) too; InitialSize is MeshSize's stored
        // value, and the fidelity and saved-geometry properties follow the
        // source even when its values are defaults.
        const COPIED: [&str; 8] = [
            "MeshContent",
            "TextureContent",
            "InitialSize",
            "PhysicalConfigData",
            "PhysicsData",
            "RenderFidelity",
            "CollisionFidelity",
            "FluidFidelity",
        ];
        for name in COPIED {
            if let Some(value) = w.dom.property_by_name(source, name) {
                w.dom.set_property_by_name(this, name, value)?;
            }
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    match (owner, name) {
        ("MeshPart", "ApplyMesh") => Some(apply_mesh),
        _ => None,
    }
}
