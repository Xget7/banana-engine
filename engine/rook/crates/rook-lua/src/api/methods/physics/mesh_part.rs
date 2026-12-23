//! `MeshPart:ApplyMesh` and `MeshPart:GetSurfaceSlotsAsync` (BE-115).
//! ApplyMesh copies a source MeshPart's mesh, texture, fidelities, mesh size
//! and saved collision geometry onto another MeshPart: the Creator Hub lists
//! the properties copied, and measured Studio wording for a nil or non-MeshPart
//! source is `ApplyMesh requires an MeshPart object`. GetSurfaceSlotsAsync is
//! documented in `docs/behavior/meshes/surface-slots.md`.

use glam::Vec3;
use mlua::Lua;
use rook_content::decode::mesh::union::physics;
use rook_dom::{Dom, DomError, EditableMesh, InstanceId, OPAQUE_CONTENT_PREFIX, OpaqueContent};
use rook_physics::{MeshHulls, box_hull, mesh_hulls};
use rook_types::{Content, Hull, Value, Vector3};

use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::threads::fire_change;
use crate::runtime::world::World;

const HULL: u32 = 1;
const BOX: u32 = 2;
const MIN_SIDE: f32 = 0.001;

pub(crate) struct Fidelities {
    pub(crate) collision: u32,
    pub(crate) render: u32,
    pub(crate) fluid: Option<u32>,
}

pub(crate) fn runtime_mesh<'a>(dom: &'a Dom, content: &Content) -> Option<&'a EditableMesh> {
    if let Some(reference) = content.as_object() {
        return dom.editable_mesh(rook_dom::content_object_id(&reference)?);
    }
    let id = content.as_uri()?.strip_prefix(OPAQUE_CONTENT_PREFIX)?;
    match dom.opaque_content(id.parse().ok()?)? {
        OpaqueContent::Mesh(mesh) => Some(mesh),
        OpaqueContent::Image(_) => None,
    }
}

fn collision_hulls(mesh: &EditableMesh, fidelity: u32) -> Vec<Hull> {
    if fidelity == BOX {
        let (center, half) = (mesh.get_center(), mesh.get_size() * 0.5);
        return (center != Vec3::ZERO)
            .then(|| box_hull(center - half, center + half))
            .flatten()
            .into_iter()
            .collect();
    }
    let triangles: Vec<[Vec3; 3]> = mesh.triangles().iter().map(|t| t.positions).collect();
    let detail = if fidelity == HULL {
        MeshHulls::Whole
    } else {
        MeshHulls::Decomposed
    };
    mesh_hulls(&triangles, detail)
}

pub(crate) fn create(
    w: &mut World,
    content: Content,
    fidelities: &Fidelities,
) -> Result<InstanceId, DomError> {
    let made = runtime_mesh(&w.dom, &content)
        .filter(|mesh| mesh.face_ids().next().is_some())
        .map(|mesh| (mesh.get_size(), collision_hulls(mesh, fidelities.collision)));
    let id = w.dom.create_by_name("MeshPart")?;
    w.dom
        .set_property_by_name(id, "MeshContent", Value::Content(content))?;
    w.dom
        .set_property_by_name(id, "CollisionFidelity", Value::Enum(fidelities.collision))?;
    w.dom
        .set_property_by_name(id, "RenderFidelity", Value::Enum(fidelities.render))?;
    if let Some(fluid) = fidelities.fluid {
        w.dom
            .set_property_by_name(id, "FluidFidelity", Value::Enum(fluid))?;
    }
    if let Some((size, hulls)) = made {
        w.dom
            .set_property_by_name(id, "InitialSize", Value::Vector3(Vector3(size)))?;
        w.dom.set_property_by_name(
            id,
            "Size",
            Value::Vector3(Vector3(size.max(Vec3::splat(MIN_SIDE)))),
        )?;
        if !hulls.is_empty() {
            w.dom.set_property_by_name(
                id,
                "PhysicalConfigData",
                Value::BinaryString(physics::encode(&hulls).into()),
            )?;
        }
    }
    Ok(id)
}

#[allow(
    clippy::disallowed_methods,
    reason = "ApplyMesh copies the source MeshPart's raw property Values, including Content, BinaryString/SharedString geometry and enums, onto the receiver"
)]
fn apply_mesh(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(source) = a.object_of(lua, 0, "MeshPart")? else {
        return Err(ScriptError("ApplyMesh requires an MeshPart object".into()));
    };
    const VIEWS: [(&str, &str); 2] = [("MeshId", "MeshContent"), ("TextureID", "TextureContent")];
    let contents = |w: &World| VIEWS.map(|(_, content)| w.dom.property_by_name(this, content));
    let before = with_world(lua, |w| contents(w));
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
    let changed = with_world(lua, |w| {
        VIEWS
            .iter()
            .zip(contents(w).iter().zip(&before))
            .filter(|(_, (now, before))| now != before)
            .filter_map(|((view, _), _)| w.dom.property_id(this, view))
            .collect::<Vec<_>>()
    });
    for property in changed {
        fire_change(lua, this, property);
    }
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
