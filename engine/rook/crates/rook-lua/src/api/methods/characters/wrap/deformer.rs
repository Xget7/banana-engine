use mlua::Lua;
use rook_dom::{EditableMesh, InstanceId};
use rook_types::Value;

use super::field::{Field, deform_cframe, deform_mesh};
use super::{
    cage_origin, cframe_arg, content_arg, has_no_mesh, mesh_part_parent, optional_cframe_arg,
    stored_mesh, validate_mesh_content, wrap_target,
};
use crate::api::methods::{RawMethod, mutate, ret_instance};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::LCFrame;

pub(super) fn native(name: &str) -> Option<RawMethod> {
    Some(match name {
        "SetCageMeshContent" => set_cage_mesh_content,
        "CreateEditableMeshAsync" => create_editable_mesh,
        "GetDeformedCFrameAsync" => get_deformed_cframe,
        _ => return None,
    })
}

fn set_cage_mesh_content(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let content = content_arg(a, 0)?;
    let origin = optional_cframe_arg(a, 1)?;
    validate_mesh_content(lua, &content)?;
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, "CageMeshContent", Value::Content(content.0.clone()))?;
        if let Some(origin) = origin {
            w.dom
                .set_property_by_name(this, "CageOrigin", Value::CFrame(origin))?;
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn require_cage(lua: &Lua, this: InstanceId, method: &str) -> ApiResult<()> {
    if has_no_mesh(lua, this, "CageMeshContent") {
        return Err(ScriptError(format!(
            "WrapDeformer:{method}(): WrapDeformer has no cage mesh set."
        )));
    }
    Ok(())
}

fn deformed_mesh(lua: &Lua, this: InstanceId) -> ApiResult<EditableMesh> {
    if with_world(lua, |w| {
        w.dom.parent(this).is_none() && !w.dom.is_destroyed(this)
    }) {
        return Err(ScriptError(
            "WrapDeformer:CreateEditableMeshAsync(): WrapDeformer has no WrapTarget. Must be parented to a MeshPart with a WrapTarget or WrapLayer."
                .into(),
        ));
    }
    let parent = mesh_part_parent(lua, this, "WrapDeformer")?;
    require_cage(lua, this, "CreateEditableMeshAsync")?;
    let source = stored_mesh(lua, parent, "MeshContent", "MeshPart")?;
    let target = wrap_target(lua, parent)?;
    let target_cage = stored_mesh(lua, target, "CageMeshContent", "WrapTarget")?;
    let deformer_cage = stored_mesh(lua, this, "CageMeshContent", "WrapDeformer")?;
    let (target_origin, deformer_origin) = with_world(lua, |w| {
        (cage_origin(&w.dom, target), cage_origin(&w.dom, this))
    });
    let field = Field::new(&target_cage, &deformer_cage, target_origin, deformer_origin)
        .map_err(ScriptError)?;
    Ok(deform_mesh(&source, &field))
}

fn create_editable_mesh(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let mesh = deformed_mesh(lua, this)?;
    let id = mutate(lua, |w| {
        let id = w.dom.create_by_name("EditableMesh")?;
        *w.dom.editable_mesh_mut(id)? = mesh;
        Ok(id)
    })?;
    ret_instance(lua, Some(id))
}

fn get_deformed_cframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let original = cframe_arg(a, 0)?;
    let parent = mesh_part_parent(lua, this, "WrapDeformer")?;
    require_cage(lua, this, "GetDeformedCFrameAsync")?;
    let source = stored_mesh(lua, parent, "MeshContent", "MeshPart")?;
    let target = wrap_target(lua, parent)?;
    let target_cage = stored_mesh(lua, target, "CageMeshContent", "WrapTarget")?;
    let deformer_cage = stored_mesh(lua, this, "CageMeshContent", "WrapDeformer")?;
    let (target_origin, deformer_origin) = with_world(lua, |w| {
        (cage_origin(&w.dom, target), cage_origin(&w.dom, this))
    });
    let field = Field::new(&target_cage, &deformer_cage, target_origin, deformer_origin)
        .map_err(ScriptError)?;
    let deformed = deform_cframe(&source, &field, original).map_err(ScriptError)?;
    Outcome::ret(lua, LCFrame(deformed))
}
