use crate::characters_area::AT;
use mlua::Lua;
use rook_dom::{EditableMesh, InstanceId};
use rook_types::Value;

use super::field::{Field, deform_cframe, deform_mesh};
use super::{
    cage_origin, cframe_arg, content_arg, has_no_mesh, optional_cframe_arg, validate_mesh_content,
};
use crate::api::methods::wrap_files::{file_mesh, wait_for_meshes};
use crate::api::methods::{RawMethod, mutate, ret_instance};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::LCFrame;

struct Cages {
    source: EditableMesh,
    field: Field,
}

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
    if content.0 != rook_types::Content::none() {
        validate_mesh_content(lua, &content)?;
    }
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

fn worn_target(lua: &Lua, this: InstanceId, method: &str) -> ApiResult<(InstanceId, InstanceId)> {
    with_world(lua, |w| {
        let part = w.dom.parent(this).filter(|&p| w.dom.is_a(p, "MeshPart"))?;
        Some((part, w.dom.find_first_child_of_class(part, "WrapTarget")?))
    })
    .ok_or_else(|| {
        ScriptError(format!(
            "WrapDeformer:{method}(): WrapDeformer has no WrapTarget. Must be parented to a MeshPart with a WrapTarget or WrapLayer."
        ))
    })
}

fn cages(lua: &Lua, this: InstanceId, method: &str) -> ApiResult<Cages> {
    let (part, target) = worn_target(lua, this, method)?;
    require_cage(lua, this, method)?;
    if has_no_mesh(lua, target, "CageMeshContent") {
        return Err(ScriptError(format!(
            "WrapDeformer:{method}(): Failed to fetch assets"
        )));
    }
    let source = file_mesh(lua, part, "MeshContent", "MeshPart")?;
    let target_cage = file_mesh(lua, target, "CageMeshContent", "WrapTarget")?;
    let deformer_cage = file_mesh(lua, this, "CageMeshContent", "WrapDeformer")?;
    let (target_origin, deformer_origin) = with_world(lua, |w| {
        (cage_origin(&w.dom, target), cage_origin(&w.dom, this))
    });
    let field = Field::new(&target_cage, &deformer_cage, target_origin, deformer_origin)
        .map_err(ScriptError)?;
    Ok(Cages { source, field })
}

fn wait_for_cages(
    lua: &Lua,
    this: InstanceId,
    method: &str,
    a: &Args,
) -> ApiResult<Option<Outcome>> {
    let holders = with_world(lua, |w| {
        let part = w.dom.parent(this);
        let target = part.and_then(|p| w.dom.find_first_child_of_class(p, "WrapTarget"));
        [
            part.map(|p| (p, "MeshContent")),
            target.map(|t| (t, "CageMeshContent")),
            Some((this, "CageMeshContent")),
        ]
    });
    let holders: Vec<_> = holders.into_iter().flatten().collect();
    wait_for_meshes(lua, this, method, a, &holders)
}

fn create_editable_mesh(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if let Some(wait) = wait_for_cages(lua, this, "CreateEditableMeshAsync", a)? {
        return Ok(wait);
    }
    let Cages { source, field } = cages(lua, this, "CreateEditableMeshAsync")?;
    let mesh = with_world(lua, |w| {
        let solved = w.area[AT].cage_solves.entry(this).or_default();
        solved.keep(&field);
        deform_mesh(&source, &field, solved)
    });
    let id = mutate(lua, |w| {
        let id = w.dom.create_by_name("EditableMesh")?;
        *w.dom.editable_mesh_mut(id)? = mesh;
        Ok(id)
    })?;
    ret_instance(lua, Some(id))
}

fn get_deformed_cframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let original = cframe_arg(a, 0)?;
    if let Some(wait) = wait_for_cages(lua, this, "GetDeformedCFrameAsync", a)? {
        return Ok(wait);
    }
    let Cages { source, field } = cages(lua, this, "GetDeformedCFrameAsync")?;
    let deformed = with_world(lua, |w| {
        let solved = w.area[AT].cage_solves.entry(this).or_default();
        solved.keep(&field);
        deform_cframe(&source, &field, solved, original)
    })
    .map_err(ScriptError)?;
    Outcome::ret(lua, LCFrame(deformed))
}
