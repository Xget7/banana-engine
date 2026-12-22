//! EditableMesh: offline mutable mesh geometry with stable IDs.
//! Behavior is documented in `docs/behavior/meshes/editable-mesh.md`.

use mlua::{IntoLua, Lua, MultiValue, Table, Value as LuaValue};
use rook_dom::{EditableMesh, InstanceId, MeshAttr, MeshError};
use rook_types::{Color3, Vector2, Vector3};

use super::RawMethod;
use crate::runtime::ctx::args::{Args, borrow_clone, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::{LCFrame, LColor3, LVector2};

mod batch;
mod bones;
mod geometry;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "EditableMesh" {
        return None;
    }
    geometry::native(name)
        .or_else(|| batch::native(name))
        .or_else(|| bones::native(name))
}

fn with_mesh<T>(
    lua: &Lua,
    this: InstanceId,
    f: impl FnOnce(&EditableMesh) -> Result<T, MeshError>,
) -> ApiResult<T> {
    with_world(lua, |w| {
        let result = match w.dom.editable_mesh(this) {
            Some(mesh) => f(mesh),
            None => f(&EditableMesh::default()),
        };
        result.map_err(|e| mesh_error(&e))
    })
}

fn with_mesh_mut<T>(
    lua: &Lua,
    this: InstanceId,
    f: impl FnOnce(&mut EditableMesh) -> Result<T, MeshError>,
) -> ApiResult<T> {
    with_world(lua, |w| {
        let mesh = w.dom.editable_mesh_mut(this)?;
        f(mesh).map_err(|e| mesh_error(&e))
    })
}

fn mesh_error(error: &MeshError) -> ScriptError {
    ScriptError(match error {
        MeshError::InvalidId { kind: "vertex", id } if (0..1 << 32).contains(id) => {
            "Unexpected EditableMesh id type. Expected Vertex id, received value that doesn't appear to be an id"
                .into()
        }
        e => e.to_string(),
    })
}

fn id_arg(a: &Args, i: usize) -> ApiResult<i64> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        LuaValue::Boolean(b) => Ok(i64::from(*b)),
        v => id_value(v),
    }
}

fn id_value(v: &LuaValue) -> ApiResult<i64> {
    number_of(v)
        .filter(|n| n.is_finite())
        .map(|n| n as i64)
        .ok_or_else(|| cast_error(v, "int64"))
}

fn id_values(values: &[LuaValue]) -> ApiResult<Vec<i64>> {
    values.iter().map(id_value).collect()
}

fn table_values(t: &Table) -> ApiResult<Vec<LuaValue>> {
    let len = t.raw_len();
    let mut values = Vec::with_capacity(len);
    for i in 1..=len {
        values.push(
            t.raw_get::<LuaValue>(i)
                .map_err(|e| ScriptError(e.to_string()))?,
        );
    }
    Ok(values)
}

fn table_arg(a: &Args, i: usize) -> ApiResult<Table> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        LuaValue::Table(t) => Ok(t.clone()),
        _ => Err(a.wrong(i, "table")),
    }
}

fn vec3_arg(a: &Args, i: usize) -> ApiResult<glam::Vec3> {
    Ok(a.vector3(i)?.0)
}

fn opt_vec3_arg(a: &Args, i: usize) -> ApiResult<Option<glam::Vec3>> {
    match a.get(i) {
        LuaValue::Nil => Ok(None),
        LuaValue::Vector(v) => Ok(Some(crate::runtime::ctx::convert::from_lua_vector(*v).0)),
        _ => Err(a.wrong(i, "Vector3")),
    }
}

fn vec2_arg(a: &Args, i: usize) -> ApiResult<glam::Vec2> {
    Ok(a.userdata::<LVector2>(i, "Vector2")?.0.0)
}

fn color3_arg(a: &Args, i: usize) -> ApiResult<Color3> {
    Ok(a.userdata::<LColor3>(i, "Color3")?.0)
}

fn cframe_arg(a: &Args, i: usize) -> ApiResult<rook_types::CFrame> {
    Ok(a.userdata::<LCFrame>(i, "CFrame")?.0)
}

fn vec3_value(v: &LuaValue) -> ApiResult<glam::Vec3> {
    match v {
        LuaValue::Vector(vec) => Ok(crate::runtime::ctx::convert::from_lua_vector(*vec).0),
        _ => Err(cast_error(v, "Vector3")),
    }
}

fn vec2_value(v: &LuaValue) -> ApiResult<glam::Vec2> {
    match v {
        LuaValue::UserData(u) => borrow_clone::<LVector2>(u)
            .map(|v| v.0.0)
            .ok_or_else(|| cast_error(v, "Vector2")),
        _ => Err(cast_error(v, "Vector2")),
    }
}

fn color3_value(v: &LuaValue) -> ApiResult<Color3> {
    match v {
        LuaValue::UserData(u) => borrow_clone::<LColor3>(u)
            .map(|c| c.0)
            .ok_or_else(|| cast_error(v, "Color3")),
        _ => Err(cast_error(v, "Color3")),
    }
}

fn cframe_value(v: &LuaValue) -> ApiResult<rook_types::CFrame> {
    match v {
        LuaValue::UserData(u) => borrow_clone::<LCFrame>(u)
            .map(|c| c.0)
            .ok_or_else(|| cast_error(v, "CFrame")),
        _ => Err(cast_error(v, "CFrame")),
    }
}

fn mesh_attr_arg(lua: &Lua, a: &Args, i: usize) -> ApiResult<MeshAttr> {
    let value = a.enum_value(lua, i, "MeshAttribute")?;
    Ok(match value {
        0 => MeshAttr::Vertex,
        1 => MeshAttr::Normal,
        2 => MeshAttr::Color,
        3 => MeshAttr::Uv,
        _ => MeshAttr::Face,
    })
}

fn facs_action_arg(lua: &Lua, a: &Args, i: usize) -> ApiResult<u32> {
    a.enum_value(lua, i, "FacsActionUnit")
}

fn facs_actions_table(lua: &Lua, t: &Table) -> ApiResult<Vec<u32>> {
    table_values(t)?
        .iter()
        .map(|v| {
            crate::types::enums::item_value(lua, v, "FacsActionUnit")
                .ok_or_else(|| cast_error(v, "FacsActionUnit"))
        })
        .collect()
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "keeps call sites uniform with the fallible Lua conversions"
)]
fn lua_vec3(_lua: &Lua, v: glam::Vec3) -> mlua::Result<LuaValue> {
    Ok(crate::runtime::ctx::convert::vector3_to_lua(Vector3(v)))
}

fn lua_vec2(lua: &Lua, v: glam::Vec2) -> mlua::Result<LuaValue> {
    LVector2(Vector2(v)).into_lua(lua)
}

fn lua_color3(lua: &Lua, c: Color3) -> mlua::Result<LuaValue> {
    LColor3(c).into_lua(lua)
}

fn lua_cframe(lua: &Lua, c: rook_types::CFrame) -> mlua::Result<LuaValue> {
    LCFrame(c).into_lua(lua)
}

fn lua_ids(lua: &Lua, ids: &[i64]) -> mlua::Result<LuaValue> {
    Ok(LuaValue::Table(
        lua.create_sequence_from(ids.iter().copied())?,
    ))
}

fn lua_nested_ids(lua: &Lua, rows: &[Vec<i64>]) -> mlua::Result<LuaValue> {
    let outer = lua.create_table_with_capacity(rows.len(), 0)?;
    for (i, row) in rows.iter().enumerate() {
        outer.raw_set(i + 1, lua_ids(lua, row)?)?;
    }
    Ok(LuaValue::Table(outer))
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "clients build every multi-return through the same ApiResult path"
)]
fn tuple(_lua: &Lua, values: impl IntoIterator<Item = LuaValue>) -> ApiResult<Outcome> {
    let mut multi = MultiValue::new();
    for value in values {
        multi.push_back(value);
    }
    Ok(Outcome::Return(multi))
}
