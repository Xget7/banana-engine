mod deformer;
mod field;
mod target;

pub(crate) use field::Solved;

use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::{
    Dom, EditableMesh, InstanceId, OPAQUE_CONTENT_PREFIX, OpaqueContent, content_object_id,
};
use rook_types::{CFrame, Content};

use super::RawMethod;
use crate::api::methods::wrap_files::{mesh_from_content, opaque_id, stored_content};
use crate::runtime::ctx::args::{Args, borrow_clone, cast_error};
use crate::runtime::ctx::{ApiResult, ScriptError, with_world};
use crate::types::{LCFrame, LContent, LVector2};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    match owner {
        "WrapDeformer" => deformer::native(name),
        "WrapTarget" => target::native(name),
        _ => None,
    }
}

fn mesh_part_parent(lua: &Lua, this: InstanceId, class: &str) -> ApiResult<InstanceId> {
    with_world(lua, |w| {
        w.dom
            .parent(this)
            .filter(|&p| w.dom.is_a(p, "MeshPart"))
            .ok_or_else(|| ScriptError(format!("{class} must be parented to a MeshPart")))
    })
}

fn cage_origin(dom: &Dom, id: InstanceId) -> CFrame {
    dom.cframe_property(id, "CageOrigin")
        .unwrap_or(CFrame::IDENTITY)
}

fn content_arg(a: &Args, i: usize) -> ApiResult<LContent> {
    match a.get(i) {
        LuaValue::Integer(_) | LuaValue::Number(_) | LuaValue::String(_) => {
            Ok(LContent(Content::from_uri(a.string(i)?)))
        }
        _ => a.userdata::<LContent>(i, "Content"),
    }
}

fn cframe_arg(a: &Args, i: usize) -> ApiResult<CFrame> {
    Ok(a.userdata::<LCFrame>(i, "CFrame")?.0)
}

fn optional_cframe_arg(a: &Args, i: usize) -> ApiResult<Option<CFrame>> {
    Ok(a.opt_userdata::<LCFrame>(i, "CFrame")?.map(|c| c.0))
}

fn optional_dict(a: &Args, i: usize) -> ApiResult<Option<Table>> {
    match a.get(i) {
        LuaValue::Nil => Ok(None),
        LuaValue::Table(t) => Ok(Some(t.clone())),
        _ => Err(a.cast_error(i, "Dictionary")),
    }
}

fn vector2_value(v: &LuaValue) -> ApiResult<glam::Vec2> {
    match v {
        LuaValue::UserData(u) => borrow_clone::<LVector2>(u)
            .map(|v| v.0.0)
            .ok_or_else(|| cast_error(v, "Vector2")),
        LuaValue::Vector(vec) => Ok(glam::Vec2::new(vec.x(), vec.y())),
        _ => Err(cast_error(v, "Vector2")),
    }
}

fn live_mesh(lua: &Lua, id: InstanceId) -> bool {
    with_world(lua, |w| {
        w.dom.get(id).is_some() && !w.dom.is_destroyed(id) && w.dom.is_a(id, "EditableMesh")
    })
}

fn live_image(lua: &Lua, id: InstanceId) -> bool {
    with_world(lua, |w| {
        w.dom.get(id).is_some() && !w.dom.is_destroyed(id) && w.dom.is_a(id, "EditableImage")
    })
}

fn image_arg(lua: &Lua, a: &Args, i: usize) -> ApiResult<InstanceId> {
    let id = a
        .object(i)?
        .ok_or_else(|| ScriptError("Unable to cast value to Object".into()))?;
    if !live_image(lua, id) {
        return Err(ScriptError(format!(
            "Parameter {} must be EditableImage",
            i + 1
        )));
    }
    Ok(id)
}

fn instance_arg(lua: &Lua, a: &Args, i: usize, class: &str) -> ApiResult<InstanceId> {
    let id = a
        .object(i)?
        .ok_or_else(|| ScriptError("Unable to cast value to Object".into()))?;
    let live = with_world(lua, |w| {
        w.dom.get(id).is_some() && !w.dom.is_destroyed(id) && w.dom.is_a(id, class)
    });
    if !live {
        return Err(ScriptError(format!("Parameter {} must be {class}", i + 1)));
    }
    Ok(id)
}

fn validate_mesh_content(lua: &Lua, content: &LContent) -> ApiResult<()> {
    if let Some(uri) = content.0.as_uri() {
        if let Some(id) = opaque_id(uri) {
            return with_world(lua, |w| match w.dom.opaque_content(id) {
                Some(OpaqueContent::Mesh(_)) => Ok(()),
                Some(OpaqueContent::Image(_)) => Err(ScriptError(
                    "Mesh content must reference an EditableMesh".into(),
                )),
                None => Err(ScriptError(
                    "Opaque content is not held by this DataModel".into(),
                )),
            });
        }
        if uri.is_empty() {
            return Err(ScriptError("Mesh content must not be empty".into()));
        }
        return Ok(());
    }
    if let Some(reference) = content.0.as_object() {
        let id = content_object_id(&reference)
            .ok_or_else(|| ScriptError("Mesh content must reference an EditableMesh".into()))?;
        if !live_mesh(lua, id) {
            return Err(ScriptError(
                "Mesh content must reference an EditableMesh".into(),
            ));
        }
        return Ok(());
    }
    Err(ScriptError("Mesh content must not be empty".into()))
}

fn has_no_mesh(lua: &Lua, holder: InstanceId, property: &str) -> bool {
    stored_content(lua, holder, property).is_none_or(|content| {
        matches!(content.value(), rbx_types::ContentType::None) || content.as_uri() == Some("")
    })
}

fn optional_stored_mesh(
    lua: &Lua,
    holder: InstanceId,
    property: &str,
) -> ApiResult<Option<EditableMesh>> {
    let Some(content) = stored_content(lua, holder, property) else {
        return Ok(None);
    };
    if matches!(content.value(), rbx_types::ContentType::None) {
        return Ok(None);
    }
    mesh_from_content(lua, &LContent(content)).map(Some)
}
