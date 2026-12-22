//! EditableMesh's batch methods.

use rook_dom::MeshError;

use super::*;

fn id_table_arg(a: &Args, i: usize) -> ApiResult<Vec<i64>> {
    let t = table_arg(a, i)?;
    id_values(&table_values(&t)?)
}

fn nested_id_table_arg(a: &Args, i: usize) -> ApiResult<Vec<Vec<i64>>> {
    let outer = table_arg(a, i)?;
    let mut rows = Vec::new();
    for value in table_values(&outer)? {
        let LuaValue::Table(inner) = value else {
            return Err(ScriptError(format!(
                "Unable to cast {} to Array",
                crate::runtime::ctx::args::cast_name(&value)
            )));
        };
        rows.push(id_values(&table_values(&inner)?)?);
    }
    Ok(rows)
}

fn batch_add(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let attr = mesh_attr_arg(lua, a, 0)?;
    let data = table_values(&table_arg(a, 1)?)?;
    let ids = match attr {
        MeshAttr::Vertex => {
            let mut positions = Vec::with_capacity(data.len());
            for v in &data {
                positions.push(vec3_value(v)?);
            }
            with_mesh_mut(lua, this, |m| m.batch_add_vertices(&positions))?
        }
        MeshAttr::Normal => {
            let mut normals = Vec::with_capacity(data.len());
            for v in &data {
                normals.push(Some(vec3_value(v)?));
            }
            with_mesh_mut(lua, this, |m| m.batch_add_normals(&normals))?
        }
        MeshAttr::Color => {
            let alphas = table_values(&table_arg(a, 2)?)?;
            if alphas.len() != data.len() {
                return Err(ScriptError(format!(
                    "Expected {} alpha values, got {}",
                    data.len(),
                    alphas.len()
                )));
            }
            let mut colors = Vec::with_capacity(data.len());
            for (color, alpha) in data.iter().zip(&alphas) {
                colors.push((
                    color3_value(color)?,
                    number_of(alpha).ok_or_else(|| cast_error(alpha, "double"))? as f32,
                ));
            }
            with_mesh_mut(lua, this, |m| m.batch_add_colors(&colors))?
        }
        MeshAttr::Uv => {
            let mut uvs = Vec::with_capacity(data.len());
            for v in &data {
                uvs.push(vec2_value(v)?);
            }
            with_mesh_mut(lua, this, |m| m.batch_add_uvs(&uvs))?
        }
        MeshAttr::Face => {
            let mut faces = Vec::with_capacity(data.len());
            for value in &data {
                let LuaValue::Table(t) = value else {
                    return Err(ScriptError(format!(
                        "Unable to cast {} to Array",
                        crate::runtime::ctx::args::cast_name(value)
                    )));
                };
                faces.push(id_values(&table_values(t)?)?);
            }
            with_mesh_mut(lua, this, |m| m.batch_add_faces(&faces))?
        }
    };
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn batch_get_face_attributes(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let attr = mesh_attr_arg(lua, a, 0)?;
    let faces = id_table_arg(a, 1)?;
    let rows = with_mesh(lua, this, |m| m.batch_get_face_attributes(attr, &faces))?;
    Outcome::ret(lua, lua_nested_ids(lua, &rows)?)
}

fn batch_get_vertex_attributes(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let attr = mesh_attr_arg(lua, a, 0)?;
    let vertices = id_table_arg(a, 1)?;
    let rows = with_mesh(lua, this, |m| {
        m.batch_get_vertex_attributes(attr, &vertices)
    })?;
    Outcome::ret(lua, lua_nested_ids(lua, &rows)?)
}

fn batch_get_vertex_face_attributes(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let attr = mesh_attr_arg(lua, a, 0)?;
    let vertices = id_table_arg(a, 1)?;
    let faces = id_table_arg(a, 2)?;
    let ids = with_mesh(lua, this, |m| {
        m.batch_get_vertex_face_attributes(attr, &vertices, &faces)
    })?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn batch_set_face_attributes(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let faces = id_table_arg(a, 0)?;
    let attrs = nested_id_table_arg(a, 1)?;
    with_mesh_mut(lua, this, |m| m.batch_set_face_attributes(&faces, &attrs))?;
    Outcome::ret(lua, ())
}

fn batch_set_vertex_face_attributes(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let vertices = id_table_arg(a, 0)?;
    let faces = id_table_arg(a, 1)?;
    let attrs = id_table_arg(a, 2)?;
    with_mesh_mut(lua, this, |m| {
        m.batch_set_vertex_face_attributes(&vertices, &faces, &attrs)
    })?;
    Outcome::ret(lua, ())
}

fn batch_remove(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !matches!(a.get(0), LuaValue::Table(_)) {
        return Err(ScriptError("BatchRemove: faceIds must be an array".into()));
    }
    let faces = id_table_arg(a, 0)?;
    with_mesh_mut(lua, this, |m| m.batch_remove_faces(&faces))?;
    Outcome::ret(lua, ())
}

fn batch_get_values(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let ids = id_table_arg(a, 0)?;
    if ids.is_empty() {
        return tuple(
            lua,
            [
                LuaValue::Table(lua.create_table()?),
                LuaValue::Table(lua.create_table()?),
            ],
        );
    }
    let kind = with_mesh(lua, this, |m| {
        let mut kind = None;
        for &id in &ids {
            let k = m
                .id_kind(id)
                .ok_or_else(|| MeshError::InvalidArgument(format!("Invalid mesh ID {id}")))?;
            if !matches!(
                k,
                MeshAttr::Vertex | MeshAttr::Normal | MeshAttr::Uv | MeshAttr::Color
            ) {
                return Err(MeshError::InvalidArgument(format!(
                    "ID {id} is not a vertex, normal, UV or color"
                )));
            }
            if let Some(prev) = kind
                && prev != k
            {
                return Err(MeshError::InvalidArgument(
                    "IDs of different attribute types cannot be mixed".into(),
                ));
            }
            kind = Some(k);
        }
        Ok(kind.expect("checked nonempty"))
    })?;
    match kind {
        MeshAttr::Vertex => {
            let values = with_mesh(lua, this, |m| m.batch_get_positions(&ids))?;
            let t = lua.create_table_with_capacity(values.len(), 0)?;
            for (i, v) in values.into_iter().enumerate() {
                t.raw_set(i + 1, lua_vec3(lua, v)?)?;
            }
            tuple(lua, [LuaValue::Table(t), LuaValue::Nil])
        }
        MeshAttr::Normal => {
            let values = with_mesh(lua, this, |m| m.batch_get_normals(&ids))?;
            let t = lua.create_table_with_capacity(values.len(), 0)?;
            for (i, v) in values.into_iter().enumerate() {
                t.raw_set(i + 1, lua_vec3(lua, v)?)?;
            }
            tuple(lua, [LuaValue::Table(t), LuaValue::Nil])
        }
        MeshAttr::Uv => {
            let values = with_mesh(lua, this, |m| m.batch_get_uvs(&ids))?;
            let t = lua.create_table_with_capacity(values.len(), 0)?;
            for (i, v) in values.into_iter().enumerate() {
                t.raw_set(i + 1, lua_vec2(lua, v)?)?;
            }
            tuple(lua, [LuaValue::Table(t), LuaValue::Nil])
        }
        MeshAttr::Color => {
            let (colors, alphas) = with_mesh(lua, this, |m| m.batch_get_colors(&ids))?;
            let cs = lua.create_table_with_capacity(colors.len(), 0)?;
            for (i, c) in colors.into_iter().enumerate() {
                cs.raw_set(i + 1, lua_color3(lua, c)?)?;
            }
            let al = lua.create_table_with_capacity(alphas.len(), 0)?;
            for (i, a) in alphas.into_iter().enumerate() {
                al.raw_set(i + 1, a)?;
            }
            tuple(lua, [LuaValue::Table(cs), LuaValue::Table(al)])
        }
        _ => unreachable!("kind checked"),
    }
}

fn batch_set_values(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let ids = id_table_arg(a, 0)?;
    if ids.is_empty() {
        return Outcome::ret(lua, ());
    }
    let kind = with_mesh(lua, this, |m| {
        m.id_kind(ids[0])
            .filter(|k| {
                matches!(
                    k,
                    MeshAttr::Vertex | MeshAttr::Normal | MeshAttr::Uv | MeshAttr::Color
                )
            })
            .ok_or_else(|| MeshError::InvalidArgument(format!("Invalid attribute ID {}", ids[0])))
    })?;
    let raw_values = a.get(1);
    if raw_values.is_nil() {
        if kind != MeshAttr::Normal {
            return Err(ScriptError(
                "values can only be nil to reset normal IDs".into(),
            ));
        }
        with_mesh_mut(lua, this, |m| m.batch_reset_normals(&ids))?;
        return Outcome::ret(lua, ());
    }
    let LuaValue::Table(values_table) = raw_values else {
        return Err(a.wrong(1, "table"));
    };
    let values = table_values(values_table)?;
    if values.len() != ids.len() {
        return Err(ScriptError(
            "ids and values must have the same length".into(),
        ));
    }
    match kind {
        MeshAttr::Vertex => {
            let mut converted = Vec::with_capacity(values.len());
            for v in &values {
                converted.push(vec3_value(v)?);
            }
            with_mesh_mut(lua, this, |m| m.batch_set_positions(&ids, &converted))?;
        }
        MeshAttr::Normal => {
            let mut converted = Vec::with_capacity(values.len());
            for v in &values {
                converted.push(vec3_value(v)?);
            }
            with_mesh_mut(lua, this, |m| m.batch_set_normals(&ids, &converted))?;
        }
        MeshAttr::Uv => {
            let mut converted = Vec::with_capacity(values.len());
            for v in &values {
                converted.push(vec2_value(v)?);
            }
            with_mesh_mut(lua, this, |m| m.batch_set_uvs(&ids, &converted))?;
        }
        MeshAttr::Color => {
            let first = &values[0];
            let is_color = matches!(
                first,
                LuaValue::UserData(u) if borrow_clone::<LColor3>(u).is_some()
            );
            if is_color {
                let mut converted = Vec::with_capacity(values.len());
                for v in &values {
                    converted.push(color3_value(v)?);
                }
                with_mesh_mut(lua, this, |m| m.batch_set_colors(&ids, &converted))?;
            } else {
                let mut converted = Vec::with_capacity(values.len());
                for v in &values {
                    converted.push(number_of(v).ok_or_else(|| cast_error(v, "double"))? as f32);
                }
                with_mesh_mut(lua, this, |m| m.batch_set_color_alphas(&ids, &converted))?;
            }
        }
        _ => unreachable!("kind checked"),
    }
    Outcome::ret(lua, ())
}

pub(super) fn native(name: &str) -> Option<RawMethod> {
    Some(match name {
        "BatchAdd" => batch_add,
        "BatchGetFaceAttributes" => batch_get_face_attributes,
        "BatchGetValues" => batch_get_values,
        "BatchGetVertexAttributes" => batch_get_vertex_attributes,
        "BatchGetVertexFaceAttributes" => batch_get_vertex_face_attributes,
        "BatchRemove" => batch_remove,
        "BatchSetFaceAttributes" => batch_set_face_attributes,
        "BatchSetValues" => batch_set_values,
        "BatchSetVertexFaceAttributes" => batch_set_vertex_face_attributes,
        _ => return None,
    })
}
