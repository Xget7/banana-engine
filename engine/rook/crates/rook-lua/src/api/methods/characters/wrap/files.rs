use mlua::{Function, IntoLua, Lua, MultiValue, Value as LuaValue};
use rook_content::ContentRef;
use rook_content::decode::mesh::Mesh;
use rook_dom::{EditableMesh, InstanceId, OPAQUE_CONTENT_PREFIX};

use super::{stored_content, stored_mesh};
use crate::api::instance::push_instance;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let wait: Function = lua
        .load(
            r#"
        local yield = coroutine.yield
        return function(self, method, ...)
            yield()
            return self[method](self, ...)
        end
    "#,
        )
        .set_name("=[rook] mesh files")
        .eval()?;
    lua.set_named_registry_value("rook.wait_for_mesh", wait)
}

pub(crate) fn wait_for_meshes(
    lua: &Lua,
    this: InstanceId,
    method: &str,
    args: &Args,
    holders: &[(InstanceId, &str)],
) -> ApiResult<Option<Outcome>> {
    let uris: Vec<String> = holders
        .iter()
        .filter_map(|&(holder, property)| {
            stored_content(lua, holder, property)?
                .as_uri()
                .map(str::to_owned)
        })
        .collect();
    wait_for_uris(lua, this, method, args, &uris)
}

pub(crate) fn wait_for_uris(
    lua: &Lua,
    this: InstanceId,
    method: &str,
    args: &Args,
    uris: &[String],
) -> ApiResult<Option<Outcome>> {
    let mut missing = Vec::new();
    for uri in uris {
        let known = uri.starts_with(OPAQUE_CONTENT_PREFIX)
            || with_world(lua, |w| {
                w.dom.asset_mesh(uri).is_some() || w.content.lost_mesh(uri)
            });
        if !known && let Some(r) = ContentRef::parse(uri) {
            missing.push((uri.to_owned(), r));
        }
    }
    if missing.is_empty() {
        return Ok(None);
    }
    let thread = lua.current_thread();
    with_world(lua, |w| w.content.wait_for_meshes(thread, missing));
    let mut values = MultiValue::new();
    values.push_back(LuaValue::UserData(push_instance(lua, this)?));
    values.push_back(method.into_lua(lua)?);
    values.extend(args.values().iter().cloned());
    let wait: Function = lua.named_registry_value("rook.wait_for_mesh")?;
    Ok(Some(Outcome::Call(wait, values)))
}

pub(crate) fn file_mesh(
    lua: &Lua,
    holder: InstanceId,
    property: &str,
    label: &str,
) -> ApiResult<EditableMesh> {
    let kept = stored_content(lua, holder, property).and_then(|content| {
        let uri = content.as_uri()?;
        with_world(lua, |w| w.dom.asset_mesh(uri).cloned())
    });
    match kept {
        Some(mesh) => Ok(mesh),
        None => stored_mesh(lua, holder, property, label),
    }
}

fn editable(mesh: &Mesh) -> Option<EditableMesh> {
    let full = mesh.levels().next()?;
    let mut out = EditableMesh::new(false);
    let mut vertices = Vec::with_capacity(mesh.positions.len());
    let mut uvs = Vec::with_capacity(mesh.uvs.len());
    for position in &mesh.positions {
        vertices.push(out.add_vertex(glam::Vec3::from_array(*position)).ok()?);
    }
    for uv in &mesh.uvs {
        uvs.push(out.add_uv(glam::Vec2::from_array(*uv)).ok()?);
    }
    let mut normals = Vec::with_capacity(mesh.normals.len());
    for normal in &mesh.normals {
        normals.push(out.add_normal(Some(glam::Vec3::from_array(*normal))).ok()?);
    }
    for triangle in mesh.indices.get(full)?.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|i| i as usize);
        let face = out
            .add_triangle(*vertices.get(a)?, *vertices.get(b)?, *vertices.get(c)?)
            .ok()?;
        if let (Some(&a), Some(&b), Some(&c)) = (uvs.get(a), uvs.get(b), uvs.get(c)) {
            out.set_face_uvs(face, &[a, b, c]).ok()?;
        }
        if let (Some(&a), Some(&b), Some(&c)) = (normals.get(a), normals.get(b), normals.get(c)) {
            out.set_face_normals(face, &[a, b, c]).ok()?;
        }
    }
    out.remove_unused().ok()?;
    Some(out)
}

pub(crate) fn deliver(lua: &Lua, request: u64, mesh: Option<&Mesh>) -> bool {
    let converted = mesh.and_then(editable);
    let waiting = with_world(lua, |w| {
        let uri = w.content.mesh_request(request)?.to_owned();
        let kept = converted.is_some();
        if let Some(mesh) = converted {
            w.dom.keep_asset_mesh(uri, mesh);
        }
        Some(w.content.mesh_arrived(request, kept))
    });
    let Some(waiting) = waiting else {
        return false;
    };
    for thread in waiting {
        crate::runtime::threads::resume(lua, &thread, ());
    }
    true
}
