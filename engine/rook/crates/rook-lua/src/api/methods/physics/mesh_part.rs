//! `MeshPart:ApplyMesh` and `MeshPart:GetSurfaceSlotsAsync` (BE-115).
//! ApplyMesh copies a source MeshPart's mesh, texture, fidelities, mesh size
//! and saved collision geometry onto another MeshPart: the Creator Hub lists
//! the properties copied, and measured Studio wording for a nil or non-MeshPart
//! source is `ApplyMesh requires an MeshPart object`. GetSurfaceSlotsAsync is
//! documented in `docs/behavior/meshes/surface-slots.md`.

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Value;

use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::World;

#[allow(
    clippy::disallowed_methods,
    reason = "ApplyMesh copies the source MeshPart's raw property Values, including Content, BinaryString/SharedString geometry and enums, onto the receiver"
)]
fn apply_mesh(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(source) = a.object_of(lua, 0, "MeshPart")? else {
        return Err(ScriptError("ApplyMesh requires an MeshPart object".into()));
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

/// The fast flag that gates surface slots, once a measurement names it.
///
/// Studio 0.751.0.7511598 Edit answers
/// `MeshPart:GetSurfaceSlotsAsync is not yet enabled` for a MeshPart outside
/// the DataModel, with or without a SurfaceAppearance, so its feature check
/// runs before the hierarchy check and the feature is off. The flag's name
/// is unresolved locally, so Rook does not guess one. Rook's mesh decoder
/// also keeps no submeshes, so it has no slots to report even for a loaded
/// mesh.
const SURFACE_SLOTS_FLAG: Option<&str> = None;

/// Whether surface slots are enabled: the measured flag, if a measurement
/// ever names one, is on. With no name, the measured state is off.
fn surface_slots_enabled(w: &World) -> bool {
    SURFACE_SLOTS_FLAG.is_some_and(|name| {
        w.fast_flags
            .get(name)
            .is_some_and(|value| value.eq_ignore_ascii_case("true"))
    })
}

/// What an enabled build does, kept for when a measurement turns the
/// feature on: the MeshPart must be in the DataModel, and the mesh content
/// provider must be reachable.
fn surface_slots(w: &World, this: InstanceId) -> ApiResult<()> {
    if !w.dom.is_ancestor_of(w.dom.root(), this) {
        return Err(ScriptError(
            "GetSurfaceSlotsAsync requires the MeshPart to be in a DataModel".into(),
        ));
    }
    let has_mesh = w
        .dom
        .read_by_name(this, "MeshContent", |v| match v {
            Value::Content(content) => {
                Some(!matches!(content.value(), rbx_types::ContentType::None))
            }
            _ => None,
        })
        .unwrap_or(false);
    if has_mesh {
        return Err(ScriptError(
            "GetSurfaceSlotsAsync could not reach the mesh content provider".into(),
        ));
    }
    Ok(())
}

fn get_surface_slots_async(lua: &Lua, this: InstanceId, _a: &Args) -> ApiResult<Outcome> {
    with_world(lua, |w| {
        if !surface_slots_enabled(w) {
            return Err(ScriptError(
                "MeshPart:GetSurfaceSlotsAsync is not yet enabled".into(),
            ));
        }
        surface_slots(w, this)
    })?;
    Outcome::ret(lua, lua.create_table()?)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    match (owner, name) {
        ("MeshPart", "ApplyMesh") => Some(apply_mesh),
        ("MeshPart", "GetSurfaceSlotsAsync") => Some(get_surface_slots_async),
        _ => None,
    }
}
