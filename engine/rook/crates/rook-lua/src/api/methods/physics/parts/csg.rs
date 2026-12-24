use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::{CFrame, Value};

use super::super::geometry_service::{BooleanKind, collect_solids_for_parts, copy_look};
use crate::api::instance::push_instance;
use crate::api::methods::default_enum;
use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

fn boolean(lua: &Lua, this: InstanceId, a: &Args, kind: BooleanKind) -> ApiResult<Outcome> {
    let method = kind.method();
    if a.get(0).is_nil() {
        return Err(a.missing(0));
    }
    if with_world(lua, |w| w.is_client) {
        return Err(ScriptError(
            "CSG API can only be called from the Server.".into(),
        ));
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
    let (main_cframe, mut solids) = collect_solids_for_parts(lua, this, &others, method)?;
    let run = |solids: &[_]| {
        kind.run(solids, false)
            .map_err(|e| ScriptError(e.replacen("GeometryService:", "BasePart:", 1)))
    };
    let Some(placed) = run(&solids)?.pop() else {
        return Outcome::ret(lua, mlua::Value::Nil);
    };
    let center = ((placed.min + placed.max) * 0.5).as_vec3();
    for solid in &mut solids {
        solid.frame.position -= center;
    }
    let pieces = run(&solids)?;
    let Some(piece) = pieces.first() else {
        return Outcome::ret(lua, mlua::Value::Nil);
    };
    if pieces.len() > 1 {
        return Err(ScriptError(format!(
            "BasePart:{method} produced more than one body"
        )));
    }
    let frame = main_cframe
        * CFrame {
            position: center,
            ..CFrame::IDENTITY
        };
    let id = mutate(lua, |w| {
        let id = w.dom.create_by_name(kind.class())?;
        w.dom.set_name(id, kind.name().to_owned())?;
        let size = Value::Vector3(rook_types::Vector3((piece.max - piece.min).as_vec3()));
        let triangles = i32::try_from(piece.triangles).unwrap_or(i32::MAX);
        for (property, value) in [
            ("CFrame", Value::CFrame(frame)),
            ("Size", size.clone()),
            ("InitialSize", size),
            ("MeshData", Value::BinaryString(piece.mesh.clone().into())),
            (
                "PhysicalConfigData",
                Value::BinaryString(piece.collision.clone().into()),
            ),
            ("TriangleCount", Value::Int32(triangles)),
            ("CollisionFidelity", Value::Enum(collision)),
            ("RenderFidelity", Value::Enum(render)),
            ("FluidFidelity", Value::Enum(fluid)),
        ] {
            w.dom.set_property_by_name(id, property, value)?;
        }
        copy_look(&mut w.dom, this, id)?;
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
