use glam::Vec3;
use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Value;

use super::super::geometry_service::{BooleanKind, collect_solids_for_parts, default_enum};
use crate::api::instance::push_instance;
use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

const COPIED: [&str; 13] = [
    "Color",
    "Material",
    "MaterialVariant",
    "Reflectance",
    "Transparency",
    "CanCollide",
    "Anchored",
    "CustomPhysicalProperties",
    "Density",
    "Elasticity",
    "ElasticityWeight",
    "Friction",
    "FrictionWeight",
];

#[allow(
    clippy::disallowed_methods,
    reason = "BasePart boolean results copy raw documented properties from the calling part"
)]
fn boolean(lua: &Lua, this: InstanceId, a: &Args, kind: BooleanKind) -> ApiResult<Outcome> {
    let method = kind.method();
    if a.get(0).is_nil() {
        return Err(a.missing(0));
    }
    let others = a.instances(0)?;
    if others.is_empty() {
        return Err(ScriptError(format!(
            "BasePart:{method} requires at least one part to {}",
            kind.verb()
        )));
    }
    for &id in &others {
        let (alive, base_part) = with_world(lua, |w| {
            let alive = w.dom.get(id).is_some() && !w.dom.is_destroyed(id);
            (alive, alive && w.dom.is_a(id, "BasePart"))
        });
        if !alive {
            return Err(ScriptError(format!(
                "Parameter 1 is not an available BasePart in {method}."
            )));
        }
        if !base_part {
            return Err(ScriptError(format!(
                "Parameter 1 must be BasePart in {method}."
            )));
        }
    }
    let linked = with_world(lua, |w| {
        let root = w.dom.root();
        std::iter::once(this)
            .chain(others.iter().copied())
            .any(|id| w.dom.is_ancestor_of(root, id))
    });
    if !linked {
        return Err(ScriptError(
            "CSG API requires at least one object to be linked to a DataModel".into(),
        ));
    }
    let collision = if a.get(1).is_nil() {
        default_enum("CollisionFidelity", "Default")?
    } else {
        a.enum_value(lua, 1, "CollisionFidelity")?
    };
    if collision != default_enum("CollisionFidelity", "Default")? {
        return Err(ScriptError(format!(
            "BasePart:{method} supports only CollisionFidelity Default offline"
        )));
    }
    let render = if a.get(2).is_nil() {
        default_enum("RenderFidelity", "Automatic")?
    } else {
        a.enum_value(lua, 2, "RenderFidelity")?
    };
    let fluid = default_enum("FluidFidelity", "Automatic")?;
    let (main_cframe, solids) = collect_solids_for_parts(lua, this, &others, method)?;
    let pieces = kind
        .run(&solids, false)
        .map_err(|e| ScriptError(e.replacen("GeometryService:", "BasePart:", 1)))?;
    let Some(piece) = pieces.first() else {
        return Outcome::ret(lua, mlua::Value::Nil);
    };
    if pieces.len() > 1 {
        return Err(ScriptError(format!(
            "BasePart:{method} produced more than one body"
        )));
    }
    let id = mutate(lua, |w| {
        let id = w.dom.create_by_name(kind.class())?;
        w.dom.set_name(id, kind.name().to_owned())?;
        let size = Vec3::new(
            (piece.max.x - piece.min.x) as f32,
            (piece.max.y - piece.min.y) as f32,
            (piece.max.z - piece.min.z) as f32,
        );
        w.dom
            .set_property_by_name(id, "CFrame", Value::CFrame(main_cframe))?;
        w.dom
            .set_property_by_name(id, "Size", Value::Vector3(rook_types::Vector3(size)))?;
        w.dom
            .set_property_by_name(id, "InitialSize", Value::Vector3(rook_types::Vector3(size)))?;
        w.dom.set_property_by_name(
            id,
            "MeshData",
            Value::BinaryString(piece.mesh.clone().into()),
        )?;
        w.dom.set_property_by_name(
            id,
            "PhysicalConfigData",
            Value::BinaryString(piece.collision.clone().into()),
        )?;
        w.dom.set_property_by_name(
            id,
            "TriangleCount",
            Value::Int32(i32::try_from(piece.triangles).unwrap_or(i32::MAX)),
        )?;
        w.dom
            .set_property_by_name(id, "CollisionFidelity", Value::Enum(collision))?;
        w.dom
            .set_property_by_name(id, "RenderFidelity", Value::Enum(render))?;
        w.dom
            .set_property_by_name(id, "FluidFidelity", Value::Enum(fluid))?;
        for name in COPIED {
            if let Some(value) = w.dom.property_by_name(this, name) {
                w.dom.set_property_by_name(id, name, value)?;
            }
        }
        Ok(id)
    })?;
    Outcome::ret(lua, push_instance(lua, id)?)
}

fn union_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    boolean(lua, this, a, BooleanKind::Union)
}

fn intersect_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    boolean(lua, this, a, BooleanKind::Intersect)
}

fn subtract_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    boolean(lua, this, a, BooleanKind::Subtract)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("BasePart", "UnionAsync") => union_async,
        ("BasePart", "IntersectAsync") => intersect_async,
        ("BasePart", "SubtractAsync") => subtract_async,
        _ => return None,
    })
}
