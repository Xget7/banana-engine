//! EditableMesh's single-element geometry methods: topology, attributes
//! and queries.

use super::*;
use crate::api::methods::tuple;

fn add_vertex(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let p = vec3_arg(a, 0)?;
    let id = with_mesh_mut(lua, this, |m| m.add_vertex(p))?;
    Outcome::ret(lua, id)
}

fn add_normal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let normal = opt_vec3_arg(a, 0)?;
    let id = with_mesh_mut(lua, this, |m| m.add_normal(normal))?;
    Outcome::ret(lua, id)
}

fn add_uv(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let uv = vec2_arg(a, 0)?;
    let id = with_mesh_mut(lua, this, |m| m.add_uv(uv))?;
    Outcome::ret(lua, id)
}

fn add_color(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let color = color3_arg(a, 0)?;
    let alpha = a.number(1)? as f32;
    let id = with_mesh_mut(lua, this, |m| m.add_color(color, alpha))?;
    Outcome::ret(lua, id)
}

/// `AddFace(...)`: the Creator Hub example passes 3 or 4 vertex IDs as
/// separate arguments, while its signature calls them a Tuple; a single
/// table of them is accepted too.
fn add_face(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let ids = if a.len() == 1
        && let LuaValue::Table(t) = a.get(0)
    {
        id_values(&table_values(t)?)?
    } else {
        let mut ids = Vec::with_capacity(a.len());
        for i in 0..a.len() {
            ids.push(id_arg(a, i)?);
        }
        ids
    };
    let id = with_mesh_mut(lua, this, |m| m.add_face(&ids))?;
    Outcome::ret(lua, id)
}

fn add_triangle(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (v0, v1, v2) = (id_arg(a, 0)?, id_arg(a, 1)?, id_arg(a, 2)?);
    let id = with_mesh_mut(lua, this, |m| m.add_triangle(v0, v1, v2))?;
    Outcome::ret(lua, id)
}

fn clear(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    with_mesh_mut(lua, this, EditableMesh::clear)?;
    Outcome::ret(lua, ())
}

fn destroy(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    crate::runtime::removal::destroy(lua, this).map_err(ScriptError::from)?;
    with_world(lua, |w| w.dom.remove_editable_mesh(this));
    Outcome::ret(lua, ())
}

fn set_position(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (id, p) = (id_arg(a, 0)?, vec3_arg(a, 1)?);
    with_mesh_mut(lua, this, |m| m.set_position(id, p))?;
    Outcome::ret(lua, ())
}

fn get_position(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let p = with_mesh(lua, this, |m| m.get_position(id))?;
    Outcome::ret(lua, lua_vec3(lua, p)?)
}

fn set_normal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (id, n) = (id_arg(a, 0)?, vec3_arg(a, 1)?);
    with_mesh_mut(lua, this, |m| m.set_normal(id, n))?;
    Outcome::ret(lua, ())
}

fn reset_normal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    with_mesh_mut(lua, this, |m| m.reset_normal(id))?;
    Outcome::ret(lua, ())
}

fn get_normal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let n = with_mesh(lua, this, |m| m.get_normal(id))?;
    Outcome::ret(lua, lua_vec3(lua, n)?)
}

fn set_uv(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (id, uv) = (id_arg(a, 0)?, vec2_arg(a, 1)?);
    with_mesh_mut(lua, this, |m| m.set_uv(id, uv))?;
    Outcome::ret(lua, ())
}

fn get_uv(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let uv = with_mesh(lua, this, |m| m.get_uv(id))?;
    Outcome::ret(lua, lua_vec2(lua, uv)?)
}

fn set_color(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (id, color) = (id_arg(a, 0)?, color3_arg(a, 1)?);
    with_mesh_mut(lua, this, |m| m.set_color(id, color))?;
    Outcome::ret(lua, ())
}

fn set_color_alpha(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (id, alpha) = (id_arg(a, 0)?, a.number(1)? as f32);
    with_mesh_mut(lua, this, |m| m.set_color_alpha(id, alpha))?;
    Outcome::ret(lua, ())
}

fn get_color(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let color = with_mesh(lua, this, |m| m.get_color(id))?;
    Outcome::ret(lua, lua_color3(lua, color)?)
}

fn get_color_alpha(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let alpha = with_mesh(lua, this, |m| m.get_color_alpha(id))?;
    Outcome::ret(lua, alpha)
}

fn get_vertices(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let ids = with_mesh(lua, this, |m| Ok(m.get_vertices()))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn get_faces(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let ids = with_mesh(lua, this, |m| Ok(m.get_faces()))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn get_normals(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let ids = with_mesh(lua, this, |m| Ok(m.get_normals()))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn get_uvs(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let ids = with_mesh(lua, this, |m| Ok(m.get_uvs()))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn get_colors(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let ids = with_mesh(lua, this, |m| Ok(m.get_colors()))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn get_face_vertices(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let face = id_arg(a, 0)?;
    let ids = with_mesh(lua, this, |m| m.get_face_vertices(face))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn get_face_normals(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let face = id_arg(a, 0)?;
    let ids = with_mesh(lua, this, |m| m.get_face_normals(face))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn get_face_uvs(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let face = id_arg(a, 0)?;
    let ids = with_mesh(lua, this, |m| m.get_face_uvs(face))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn get_face_colors(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let face = id_arg(a, 0)?;
    let ids = with_mesh(lua, this, |m| m.get_face_colors(face))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn set_face_vertices(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let face = id_arg(a, 0)?;
    let ids = id_values(&table_values(&table_arg(a, 1)?)?)?;
    with_mesh_mut(lua, this, |m| m.set_face_vertices(face, &ids))?;
    Outcome::ret(lua, ())
}

fn set_face_normals(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let face = id_arg(a, 0)?;
    let ids = id_values(&table_values(&table_arg(a, 1)?)?)?;
    with_mesh_mut(lua, this, |m| m.set_face_normals(face, &ids))?;
    Outcome::ret(lua, ())
}

fn set_face_uvs(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let face = id_arg(a, 0)?;
    let ids = id_values(&table_values(&table_arg(a, 1)?)?)?;
    with_mesh_mut(lua, this, |m| m.set_face_uvs(face, &ids))?;
    Outcome::ret(lua, ())
}

fn set_face_colors(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let face = id_arg(a, 0)?;
    let ids = id_values(&table_values(&table_arg(a, 1)?)?)?;
    with_mesh_mut(lua, this, |m| m.set_face_colors(face, &ids))?;
    Outcome::ret(lua, ())
}

fn get_vertex_face_normal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (vertex, face) = (id_arg(a, 0)?, id_arg(a, 1)?);
    let id = with_mesh(lua, this, |m| m.get_vertex_face_normal(vertex, face))?;
    Outcome::ret(lua, id)
}

fn get_vertex_face_uv(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (vertex, face) = (id_arg(a, 0)?, id_arg(a, 1)?);
    let id = with_mesh(lua, this, |m| m.get_vertex_face_uv(vertex, face))?;
    Outcome::ret(lua, id)
}

fn get_vertex_face_color(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (vertex, face) = (id_arg(a, 0)?, id_arg(a, 1)?);
    let id = with_mesh(lua, this, |m| m.get_vertex_face_color(vertex, face))?;
    Outcome::ret(lua, id)
}

fn set_vertex_face_normal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (vertex, face, id) = (id_arg(a, 0)?, id_arg(a, 1)?, id_arg(a, 2)?);
    with_mesh_mut(lua, this, |m| m.set_vertex_face_normal(vertex, face, id))?;
    Outcome::ret(lua, ())
}

fn set_vertex_face_uv(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (vertex, face, id) = (id_arg(a, 0)?, id_arg(a, 1)?, id_arg(a, 2)?);
    with_mesh_mut(lua, this, |m| m.set_vertex_face_uv(vertex, face, id))?;
    Outcome::ret(lua, ())
}

fn set_vertex_face_color(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (vertex, face, id) = (id_arg(a, 0)?, id_arg(a, 1)?, id_arg(a, 2)?);
    with_mesh_mut(lua, this, |m| m.set_vertex_face_color(vertex, face, id))?;
    Outcome::ret(lua, ())
}

fn one_id_list(
    lua: &Lua,
    this: InstanceId,
    f: fn(&EditableMesh, i64) -> Result<Vec<i64>, MeshError>,
    a: &Args,
) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let ids = with_mesh(lua, this, |m| f(m, id))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn get_vertex_faces(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_vertex_faces, a)
}

fn get_adjacent_vertices(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_adjacent_vertices, a)
}

fn get_adjacent_faces(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_adjacent_faces, a)
}

fn get_vertex_normals(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_vertex_normals, a)
}

fn get_vertex_uvs(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_vertex_uvs, a)
}

fn get_vertex_colors(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_vertex_colors, a)
}

fn get_faces_with_normal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_faces_with_normal, a)
}

fn get_faces_with_uv(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_faces_with_uv, a)
}

fn get_faces_with_color(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_faces_with_color, a)
}

fn get_vertices_with_normal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_vertices_with_normal, a)
}

fn get_vertices_with_uv(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_vertices_with_uv, a)
}

fn get_vertices_with_color(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_vertices_with_color, a)
}

fn get_faces_with_attribute(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_faces_with_attribute, a)
}

fn get_vertices_with_attribute(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    one_id_list(lua, this, EditableMesh::get_vertices_with_attribute, a)
}

fn remove_face(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let face = id_arg(a, 0)?;
    with_mesh_mut(lua, this, |m| m.remove_face(face))?;
    Outcome::ret(lua, ())
}

fn remove_unused(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let ids = with_mesh_mut(lua, this, EditableMesh::remove_unused)?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn triangulate(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    with_mesh_mut(lua, this, EditableMesh::triangulate)?;
    Outcome::ret(lua, ())
}

fn merge_vertices(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let tolerance = a.number(0)? as f32;
    let mapping = with_mesh_mut(lua, this, |m| m.merge_vertices(tolerance))?;
    let t = lua.create_table()?;
    for (old, new) in mapping {
        t.raw_set(old.to_string(), new)?;
    }
    Outcome::ret(lua, t)
}

fn id_debug_string(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let s = with_mesh(lua, this, |m| m.id_debug_string(id))?;
    Outcome::ret(lua, s)
}

fn get_center(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let v = with_mesh(lua, this, |m| Ok(m.get_center()))?;
    Outcome::ret(lua, lua_vec3(lua, v)?)
}

fn get_size(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let v = if is_destroyed(lua, this) {
        glam::Vec3::NEG_INFINITY
    } else {
        with_mesh(lua, this, |m| Ok(m.get_size()))?
    };
    Outcome::ret(lua, lua_vec3(lua, v)?)
}

fn find_closest_vertex(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let p = vec3_arg(a, 0)?;
    let id = with_mesh(lua, this, |m| m.find_closest_vertex(p))?;
    Outcome::ret(lua, id)
}

fn find_vertices_within_sphere(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let center = vec3_arg(a, 0)?;
    let radius = a.number(1)? as f32;
    let ids = with_mesh(lua, this, |m| m.find_vertices_within_sphere(center, radius))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn surface_hit_tuple(
    lua: &Lua,
    hit: (i64, glam::Vec3, glam::Vec3, [i64; 3]),
) -> ApiResult<Outcome> {
    let (face, point, bary, v) = hit;
    tuple([
        mlua::IntoLua::into_lua(face, lua)?,
        lua_vec3(lua, point)?,
        lua_vec3(lua, bary)?,
        mlua::IntoLua::into_lua(v[0], lua)?,
        mlua::IntoLua::into_lua(v[1], lua)?,
        mlua::IntoLua::into_lua(v[2], lua)?,
    ])
}

fn find_closest_point_on_surface(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let p = vec3_arg(a, 0)?;
    let hit = with_mesh(lua, this, |m| m.find_closest_point_on_surface(p))?;
    surface_hit_tuple(lua, hit)
}

fn raycast_local(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let origin = vec3_arg(a, 0)?;
    let direction = vec3_arg(a, 1)?;
    let hit = with_mesh(lua, this, |m| Ok(m.raycast_local(origin, direction)))?;
    match hit {
        Some(hit) => surface_hit_tuple(lua, hit),
        None if is_destroyed(lua, this) => Outcome::ret(lua, ()),
        None => Outcome::ret(lua, LuaValue::Nil),
    }
}

fn is_destroyed(lua: &Lua, this: InstanceId) -> bool {
    with_world(lua, |w| w.dom.is_destroyed(this))
}

pub(super) fn native(name: &str) -> Option<RawMethod> {
    Some(match name {
        "AddColor" => add_color,
        "AddFace" => add_face,
        "AddNormal" => add_normal,
        "AddTriangle" => add_triangle,
        "AddUV" => add_uv,
        "AddVertex" => add_vertex,
        "Clear" => clear,
        "Destroy" => destroy,
        "FindClosestPointOnSurface" => find_closest_point_on_surface,
        "FindClosestVertex" => find_closest_vertex,
        "FindVerticesWithinSphere" => find_vertices_within_sphere,
        "GetAdjacentFaces" => get_adjacent_faces,
        "GetAdjacentVertices" => get_adjacent_vertices,
        "GetCenter" => get_center,
        "GetColor" => get_color,
        "GetColorAlpha" => get_color_alpha,
        "GetColors" => get_colors,
        "GetFaceColors" => get_face_colors,
        "GetFaceNormals" => get_face_normals,
        "GetFaces" => get_faces,
        "GetFacesWithAttribute" => get_faces_with_attribute,
        "GetFacesWithColor" => get_faces_with_color,
        "GetFacesWithNormal" => get_faces_with_normal,
        "GetFacesWithUV" => get_faces_with_uv,
        "GetFaceUVs" => get_face_uvs,
        "GetFaceVertices" => get_face_vertices,
        "GetNormal" => get_normal,
        "GetNormals" => get_normals,
        "GetPosition" => get_position,
        "GetSize" => get_size,
        "GetUV" => get_uv,
        "GetUVs" => get_uvs,
        "GetVertexColors" => get_vertex_colors,
        "GetVertexFaceColor" => get_vertex_face_color,
        "GetVertexFaceNormal" => get_vertex_face_normal,
        "GetVertexFaceUV" => get_vertex_face_uv,
        "GetVertexFaces" => get_vertex_faces,
        "GetVertexNormals" => get_vertex_normals,
        "GetVertexUVs" => get_vertex_uvs,
        "GetVertices" => get_vertices,
        "GetVerticesWithAttribute" => get_vertices_with_attribute,
        "GetVerticesWithColor" => get_vertices_with_color,
        "GetVerticesWithNormal" => get_vertices_with_normal,
        "GetVerticesWithUV" => get_vertices_with_uv,
        "IdDebugString" => id_debug_string,
        "MergeVertices" => merge_vertices,
        "RaycastLocal" => raycast_local,
        "RemoveFace" => remove_face,
        "RemoveUnused" => remove_unused,
        "ResetNormal" => reset_normal,
        "SetColor" => set_color,
        "SetColorAlpha" => set_color_alpha,
        "SetFaceColors" => set_face_colors,
        "SetFaceNormals" => set_face_normals,
        "SetFaceUVs" => set_face_uvs,
        "SetFaceVertices" => set_face_vertices,
        "SetNormal" => set_normal,
        "SetPosition" => set_position,
        "SetUV" => set_uv,
        "SetVertexFaceColor" => set_vertex_face_color,
        "SetVertexFaceNormal" => set_vertex_face_normal,
        "SetVertexFaceUV" => set_vertex_face_uv,
        "Triangulate" => triangulate,
        _ => return None,
    })
}
