use mlua::{Function, IntoLua, Lua, MultiValue, Value as LuaValue};
use rook_content::ContentRef;
use rook_content::decode::mesh::Mesh;
use rook_dom::{
    EditableMesh, InstanceId, OPAQUE_CONTENT_PREFIX, OpaqueContent, content_object_id,
    generated_content_id,
};
use rook_types::Content;

use crate::api::instance::push_instance;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::LContent;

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

pub(crate) fn opaque_id(uri: &str) -> Option<u64> {
    uri.strip_prefix(OPAQUE_CONTENT_PREFIX)?.parse().ok()
}

pub(crate) fn mesh_from_content(lua: &Lua, content: &LContent) -> ApiResult<EditableMesh> {
    if let Some(uri) = content.0.as_uri() {
        if let Some(id) = generated_content_id(uri) {
            return with_world(lua, |w| w.dom.generated_mesh(id).cloned())
                .ok_or_else(|| ScriptError("Mesh content must not be empty".into()));
        }
        if let Some(id) = opaque_id(uri) {
            return with_world(lua, |w| match w.dom.opaque_content(id) {
                Some(OpaqueContent::Mesh(mesh)) => Ok(mesh.as_ref().clone()),
                Some(OpaqueContent::Image(_)) => Err(ScriptError(
                    "Content holds an EditableImage, not an EditableMesh".into(),
                )),
                None => Err(ScriptError(
                    "Opaque content is not held by this DataModel".into(),
                )),
            });
        }
        if uri.is_empty() {
            return Err(ScriptError("Mesh content must not be empty".into()));
        }
        return Err(ScriptError(format!(
            "Wrap cannot load mesh content \"{uri}\" offline"
        )));
    }
    if let Some(reference) = content.0.as_object() {
        return with_world(lua, |w| {
            let id = content_object_id(&reference).ok_or_else(|| {
                ScriptError("Content object does not name a live EditableMesh".into())
            })?;
            if w.dom.get(id).is_none() || w.dom.is_destroyed(id) || !w.dom.is_a(id, "EditableMesh")
            {
                return Err(ScriptError(
                    "Content object does not name a live EditableMesh".into(),
                ));
            }
            w.dom
                .editable_mesh(id)
                .cloned()
                .ok_or_else(|| ScriptError("EditableMesh has been destroyed".into()))
        });
    }
    Err(ScriptError("Mesh content must not be empty".into()))
}

pub(crate) fn stored_content(lua: &Lua, holder: InstanceId, property: &str) -> Option<Content> {
    with_world(lua, |w| {
        w.dom.read_by_name(holder, property, |value| match value {
            rook_types::Value::Content(content) => Some(content.clone()),
            _ => None,
        })
    })
}

pub(crate) fn stored_mesh(
    lua: &Lua,
    holder: InstanceId,
    property: &str,
    label: &str,
) -> ApiResult<EditableMesh> {
    let content = stored_content(lua, holder, property)
        .ok_or_else(|| ScriptError(format!("{label} has no mesh content")))?;
    mesh_from_content(lua, &LContent(content))
}
