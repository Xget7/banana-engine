//! `MeshPart:ApplyMesh` and `MeshPart:GetSurfaceSlotsAsync` (BE-115).
//! ApplyMesh copies a source MeshPart's mesh, texture, fidelities, mesh size
//! and saved collision geometry onto another MeshPart: the Creator Hub lists
//! the properties copied, and measured Studio wording for a nil or non-MeshPart
//! source is `ApplyMesh requires an MeshPart object`. GetSurfaceSlotsAsync is
//! documented in `docs/behavior/meshes/surface-slots.md`.

use glam::Vec3;
use mlua::{Lua, Value as LuaValue};
use rook_content::ContentRef;
use rook_content::decode::mesh::union::physics;
use rook_dom::{
    Dom, DomError, EditableMesh, InstanceId, OPAQUE_CONTENT_PREFIX, OpaqueContent,
    generated_content_id,
};
use rook_physics::{MeshHulls, box_hull, mesh_hulls};
use rook_types::{Content, Hull, SavedMass, Value, Vector3};
use rustc_hash::FxHashMap;

use crate::api::methods::{RawMethod, mutate, ret_instance};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::World;

const HULL: u32 = 1;
const BOX: u32 = 2;
const PRECISE: u32 = 3;
const MIN_SIDE: f32 = 0.001;
const MIN_VOLUME: f32 = 1e-6;
const HALF_SHEET: f32 = 2e-6;
const FLAT_HULL_DEPTH: f32 = 2.5;

pub(crate) struct Fidelities {
    pub collision: u32,
    pub(crate) render: u32,
    pub(crate) fluid: Option<u32>,
}

pub(crate) fn runtime_mesh<'a>(dom: &'a Dom, content: &Content) -> Option<&'a EditableMesh> {
    if let Some(reference) = content.as_object() {
        return dom.editable_mesh(rook_dom::content_object_id(&reference)?);
    }
    let uri = content.as_uri()?;
    if let Some(id) = generated_content_id(uri) {
        return dom.generated_mesh(id);
    }
    let Some(id) = uri.strip_prefix(OPAQUE_CONTENT_PREFIX) else {
        return dom.asset_mesh(uri);
    };
    match dom.opaque_content(id.parse().ok()?)? {
        OpaqueContent::Mesh(mesh) => Some(mesh),
        OpaqueContent::Image(_) => None,
    }
}

fn closed_mass(mesh: &EditableMesh) -> Option<SavedMass> {
    let mut surface = Hull {
        positions: Vec::new(),
        indices: Vec::new(),
    };
    let mut open: FxHashMap<[[u32; 3]; 2], i32> = FxHashMap::default();
    for triangle in mesh.triangles() {
        let corners = triangle
            .positions
            .map(|p| (p + Vec3::ZERO).to_array().map(f32::to_bits));
        for side in 0..3 {
            let (from, to) = (corners[side], corners[(side + 1) % 3]);
            let (edge, way) = if from <= to {
                ([from, to], 1)
            } else {
                ([to, from], -1)
            };
            *open.entry(edge).or_default() += way;
        }
        for p in triangle.positions {
            surface.indices.push(surface.positions.len() as u32);
            surface.positions.push(p.to_array());
        }
    }
    if open.values().any(|&count| count != 0) {
        return None;
    }
    let mass = physics::solid_mass(&surface);
    (mass.volume > MIN_VOLUME).then_some(mass)
}

fn outward(triangle: &[Vec3; 3]) -> Option<Vec3> {
    let [a, b, c] = *triangle;
    (b - a).cross(c - a).try_normalize()
}

fn slack(triangles: &[[Vec3; 3]]) -> f32 {
    let (lo, hi) = triangles
        .iter()
        .flatten()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), &p| {
            (lo.min(p), hi.max(p))
        });
    1e-4 * (hi - lo).max_element().max(1.0)
}

fn convex(triangles: &[[Vec3; 3]], slack: f32) -> bool {
    triangles.iter().all(|triangle| {
        outward(triangle).is_none_or(|out| {
            triangles
                .iter()
                .flatten()
                .all(|&p| out.dot(p - triangle[0]) <= slack)
        })
    })
}

pub(crate) fn is_box(triangles: &[[Vec3; 3]]) -> bool {
    let mut faces: Vec<Vec3> = Vec::new();
    let square = triangles.iter().filter_map(outward).all(|out| {
        if faces.iter().all(|face| face.dot(out) < 1.0 - 1e-4) {
            let skew = faces.iter().any(|face| {
                let along = face.dot(out);
                along.abs() > 1e-2 && along > -1.0 + 1e-4
            });
            if skew {
                return false;
            }
            faces.push(out);
        }
        faces.len() <= 6
    });
    square && faces.len() == 6 && convex(triangles, slack(triangles))
}

fn slab_hull(low: Vec3, high: Vec3) -> Hull {
    let positions = (0..8)
        .map(|i| {
            let pick = |bit, low: f32, high: f32| if i & bit == 0 { low } else { high };
            [
                pick(4, low.x, high.x),
                pick(2, low.y, high.y),
                pick(1, low.z, high.z),
            ]
        })
        .collect();
    let indices = vec![
        0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4,
        1, 5, 7, 1, 7, 3,
    ];
    Hull { positions, indices }
}

fn sheet_hull(triangle: &[Vec3; 3]) -> Option<Hull> {
    let lift = outward(triangle)? * HALF_SHEET;
    let positions = [lift, -lift]
        .iter()
        .flat_map(|&by| triangle.map(|p| (p + by).to_array()))
        .collect();
    let indices = vec![
        0, 1, 2, 3, 5, 4, 0, 3, 4, 0, 4, 1, 1, 4, 5, 1, 5, 2, 2, 5, 3, 2, 3, 0,
    ];
    Some(Hull { positions, indices })
}

fn flat_collision(mesh: &EditableMesh, fidelity: u32) -> (Vec<Hull>, Option<SavedMass>) {
    let (center, size) = (mesh.get_center(), mesh.get_size());
    let half = size.max(Vec3::splat(MIN_SIDE)) * 0.5;
    let slab = slab_hull(center - half, center + half);
    let thin = size.cmplt(Vec3::splat(MIN_SIDE));
    if fidelity == BOX || thin.bitmask().count_ones() != 1 {
        return (vec![slab], None);
    }
    let triangles = mesh.triangles();
    if fidelity == HULL {
        let across = Vec3::select(thin, Vec3::INFINITY, size).min_element();
        let half = Vec3::select(thin, Vec3::splat(across * FLAT_HULL_DEPTH), size);
        let wide = slab_hull(center - half, center + half);
        let area: f32 = triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.positions;
                (b - a).cross(c - a).length() * 0.5
            })
            .sum();
        let mut mass = physics::solid_mass(&wide);
        let share = area * FLAT_HULL_DEPTH / mass.volume;
        mass.volume *= share;
        mass.inertia = mass.inertia.map(|i| i * share);
        return (vec![wide], Some(mass));
    }
    let weighed = Vec3::select(thin, half, half + Vec3::splat(MIN_SIDE * 0.5));
    let mass = physics::solid_mass(&slab_hull(center - weighed, center + weighed));
    let sheets = triangles
        .iter()
        .filter_map(|t| sheet_hull(&t.positions))
        .collect();
    (sheets, Some(mass))
}

fn collision_hulls(mesh: &EditableMesh, fidelity: u32, weighed: bool) -> Vec<Hull> {
    if fidelity == BOX {
        let (center, half) = (mesh.get_center(), mesh.get_size() * 0.5);
        return (weighed || center != Vec3::ZERO)
            .then(|| box_hull(center - half, center + half))
            .flatten()
            .into_iter()
            .collect();
    }
    let triangles: Vec<[Vec3; 3]> = mesh.triangles().iter().map(|t| t.positions).collect();
    let detail = match fidelity {
        HULL => MeshHulls::Whole,
        PRECISE => MeshHulls::Decomposed,
        _ => MeshHulls::Approximate,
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
        .map(|mesh| {
            let closed = closed_mass(mesh);
            let (hulls, mass) = if mesh.get_size().min_element() < MIN_SIDE {
                flat_collision(mesh, fidelities.collision)
            } else {
                let hulls = collision_hulls(mesh, fidelities.collision, closed.is_some());
                (hulls, closed)
            };
            let triangles: Vec<_> = mesh.triangles().iter().map(|t| t.positions).collect();
            (mesh.get_size(), hulls, mass, is_box(&triangles))
        });
    let id = w.dom.create_by_name("MeshPart")?;
    w.dom
        .set_property_by_name(id, "MeshContent", Value::Content(content))?;
    let shaped = made.as_ref().is_some_and(|(.., boxed)| !boxed);
    let reported = if fidelities.collision == BOX && shaped {
        HULL
    } else {
        fidelities.collision
    };
    w.dom
        .set_property_by_name(id, "CollisionFidelity", Value::Enum(reported))?;
    w.dom
        .set_property_by_name(id, "RenderFidelity", Value::Enum(fidelities.render))?;
    if let Some(fluid) = fidelities.fluid {
        w.dom
            .set_property_by_name(id, "FluidFidelity", Value::Enum(fluid))?;
    }
    if let Some((size, hulls, mass, _)) = made {
        w.dom.set_property_by_name(
            id,
            "InitialSize",
            Value::Vector3(Vector3(size.max(Vec3::splat(MIN_SIDE)))),
        )?;
        w.dom.set_property_by_name(
            id,
            "Size",
            Value::Vector3(Vector3(size.max(Vec3::splat(MIN_SIDE)))),
        )?;
        if !hulls.is_empty() {
            let mut blob = mass.map_or_else(
                || physics::encode(&hulls),
                |mass| physics::encode_with_mass(&hulls, &mass),
            );
            if fidelities.collision == PRECISE && size.min_element() >= MIN_SIDE {
                physics::mark_live(&mut blob);
            }
            w.dom.set_property_by_name(
                id,
                "PhysicalConfigData",
                Value::BinaryString(blob.into()),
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

fn mesh_id_arg(a: &Args, i: usize) -> ApiResult<Content> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        LuaValue::String(s) => Ok(Content::from_uri(s.to_string_lossy())),
        _ => Err(a.cast_error(i, "ContentId")),
    }
}

fn validate_mesh(content: &Content) -> ApiResult<()> {
    match content.as_uri() {
        Some(uri) if !uri.is_empty() => match ContentRef::parse(uri) {
            Some(_) => Ok(()),
            None => Err(ScriptError(format!(
                "Mesh content \"{uri}\" is not a valid content id"
            ))),
        },
        _ => Err(ScriptError("Mesh content must not be empty".into())),
    }
}

fn create_mesh_part_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let content = mesh_id_arg(a, 0)?;
    let collision = a.enum_value(lua, 1, "CollisionFidelity")?;
    let render = a.enum_value(lua, 2, "RenderFidelity")?;
    validate_mesh(&content)?;
    let fidelities = Fidelities {
        collision,
        render,
        fluid: None,
    };
    let id = mutate(lua, |w| create(w, content, &fidelities))?;
    ret_instance(lua, Some(id))
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    match (owner, name) {
        ("InsertService", "CreateMeshPartAsync") => Some(create_mesh_part_async),
        ("MeshPart", "ApplyMesh") => Some(apply_mesh),
        ("MeshPart", "GetSurfaceSlotsAsync") => Some(get_surface_slots_async),
        _ => None,
    }
}
