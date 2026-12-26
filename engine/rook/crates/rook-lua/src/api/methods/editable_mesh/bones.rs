//! EditableMesh's bone, skinning and FACS pose methods.

use super::*;
use crate::api::methods::tuple;

fn add_bone(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let props = table_arg(a, 0)?;
    let get = |key: &str| -> ApiResult<LuaValue> {
        props
            .raw_get::<LuaValue>(key)
            .map_err(|e| ScriptError(e.to_string()))
    };
    let missing = |key: &str| ScriptError(format!("Missing bone {key} value"));
    let name = match get("Name")? {
        LuaValue::Nil => return Err(missing("Name")),
        LuaValue::String(s) => s.to_string_lossy(),
        v => return Err(cast_error(&v, "string")),
    };
    let parent = match get("ParentId")? {
        LuaValue::Nil => None,
        v => {
            let id = id_value(&v)?;
            if id == 0 { None } else { Some(id) }
        }
    };
    let cframe = match get("CFrame")? {
        LuaValue::Nil => return Err(missing("CFrame")),
        v => cframe_value(&v)?,
    };
    let is_virtual = match get("Virtual")? {
        LuaValue::Nil => return Err(missing("Virtual")),
        LuaValue::Boolean(b) => b,
        v => return Err(cast_error(&v, "bool")),
    };
    let id = with_mesh_mut(lua, this, |m| m.add_bone(name, parent, cframe, is_virtual))?;
    Outcome::ret(lua, id)
}

fn remove_bone(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    with_mesh_mut(lua, this, |m| m.remove_bone(id))?;
    Outcome::ret(lua, ())
}

fn get_bone_by_name(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let id = with_mesh(lua, this, |m| m.get_bone_by_name(&name))?;
    Outcome::ret(lua, id)
}

fn get_bone_name(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let name = with_mesh(lua, this, |m| m.get_bone_name(id))?;
    Outcome::ret(lua, name)
}

fn set_bone_name(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (id, name) = (id_arg(a, 0)?, a.string(1)?);
    with_mesh_mut(lua, this, |m| m.set_bone_name(id, name))?;
    Outcome::ret(lua, ())
}

fn get_bone_cframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let cf = with_mesh(lua, this, |m| m.get_bone_cframe(id))?;
    Outcome::ret(lua, lua_cframe(lua, cf)?)
}

fn set_bone_cframe(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (id, cf) = (id_arg(a, 0)?, cframe_arg(a, 1)?);
    with_mesh_mut(lua, this, |m| m.set_bone_cframe(id, cf))?;
    Outcome::ret(lua, ())
}

fn get_bone_is_virtual(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let v = with_mesh(lua, this, |m| m.get_bone_is_virtual(id))?;
    Outcome::ret(lua, v)
}

fn set_bone_is_virtual(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let v = match a.get(1) {
        LuaValue::Boolean(b) => *b,
        v => return Err(cast_error(v, "bool")),
    };
    with_mesh_mut(lua, this, |m| m.set_bone_is_virtual(id, v))?;
    Outcome::ret(lua, ())
}

fn get_bone_parent(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = id_arg(a, 0)?;
    let parent = with_mesh(lua, this, |m| m.get_bone_parent(id))?;
    Outcome::ret(lua, parent.unwrap_or(0))
}

fn set_bone_parent(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (id, parent_id) = (id_arg(a, 0)?, id_arg(a, 1)?);
    let parent = if parent_id == 0 {
        None
    } else {
        Some(parent_id)
    };
    with_mesh_mut(lua, this, |m| m.set_bone_parent(id, parent))?;
    Outcome::ret(lua, ())
}

fn get_bones(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let ids = with_mesh(lua, this, |m| Ok(m.get_bones()))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn get_vertex_bones(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let vertex = id_arg(a, 0)?;
    let ids = with_mesh(lua, this, |m| m.get_vertex_bones(vertex))?;
    Outcome::ret(lua, lua_ids(lua, &ids)?)
}

fn set_vertex_bones(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let vertex = id_arg(a, 0)?;
    let bones = id_table_arg_local(a, 1)?;
    with_mesh_mut(lua, this, |m| m.set_vertex_bones(vertex, &bones))?;
    Outcome::ret(lua, ())
}

fn get_vertex_bone_weights(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let vertex = id_arg(a, 0)?;
    let weights = with_mesh(lua, this, |m| m.get_vertex_bone_weights(vertex))?;
    let t = lua.create_table_with_capacity(weights.len(), 0)?;
    for (i, w) in weights.into_iter().enumerate() {
        t.raw_set(i + 1, w)?;
    }
    Outcome::ret(lua, t)
}

fn set_vertex_bone_weights(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let vertex = id_arg(a, 0)?;
    let table = table_arg(a, 1)?;
    let mut weights = Vec::new();
    for v in table_values(&table)? {
        weights.push(number_of(&v).ok_or_else(|| cast_error(&v, "double"))? as f32);
    }
    with_mesh_mut(lua, this, |m| m.set_vertex_bone_weights(vertex, &weights))?;
    Outcome::ret(lua, ())
}

fn id_table_arg_local(a: &Args, i: usize) -> ApiResult<Vec<i64>> {
    let t = table_arg(a, i)?;
    id_values(&table_values(&t)?)
}

fn facs_pairs(
    lua: &Lua,
    bone_table: &Table,
    cframe_table: &Table,
) -> ApiResult<Vec<(i64, rook_types::CFrame)>> {
    let bone_values = table_values(bone_table)?;
    let cframe_values = table_values(cframe_table)?;
    let n = bone_values.len();
    let m = cframe_values.len();
    if n != m {
        return Err(ScriptError(format!(
            "Expected the same number of bone IDs and CFrames, got {n} and {m}"
        )));
    }
    let mut pairs = Vec::with_capacity(n);
    for (bone, cframe) in bone_values.iter().zip(&cframe_values) {
        pairs.push((id_value(bone)?, cframe_value(cframe)?));
    }
    let _ = lua;
    Ok(pairs)
}

fn facs_tables(lua: &Lua, pairs: Vec<(i64, rook_types::CFrame)>) -> ApiResult<Outcome> {
    let bones = lua.create_table_with_capacity(pairs.len(), 0)?;
    let cframes = lua.create_table_with_capacity(pairs.len(), 0)?;
    for (i, (bone, cframe)) in pairs.into_iter().enumerate() {
        bones.raw_set(i + 1, bone)?;
        cframes.raw_set(i + 1, lua_cframe(lua, cframe)?)?;
    }
    tuple([LuaValue::Table(bones), LuaValue::Table(cframes)])
}

fn get_facs_poses(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let actions = with_mesh(lua, this, |m| Ok(m.get_facs_poses()))?;
    let t = lua.create_table_with_capacity(actions.len(), 0)?;
    for (i, action) in actions.into_iter().enumerate() {
        t.raw_set(
            i + 1,
            crate::types::enums::enum_item(lua, "FacsActionUnit", action)?,
        )?;
    }
    Outcome::ret(lua, t)
}

fn get_facs_pose(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let action = facs_action_arg(lua, a, 0)?;
    let pairs = with_mesh(lua, this, |m| Ok(m.get_facs_pose(action)))?;
    facs_tables(lua, pairs)
}

fn set_facs_pose(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let action = facs_action_arg(lua, a, 0)?;
    let pairs = facs_pairs(lua, &table_arg(a, 1)?, &table_arg(a, 2)?)?;
    with_mesh_mut(lua, this, |m| m.set_facs_pose(action, &pairs))?;
    Outcome::ret(lua, ())
}

fn set_facs_bone_pose(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let action = facs_action_arg(lua, a, 0)?;
    let (bone, cframe) = (id_arg(a, 1)?, cframe_arg(a, 2)?);
    with_mesh_mut(lua, this, |m| m.set_facs_bone_pose(action, bone, cframe))?;
    Outcome::ret(lua, ())
}

fn get_facs_corrective_poses(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let poses = with_mesh(lua, this, |m| Ok(m.get_facs_corrective_poses()))?;
    let outer = lua.create_table_with_capacity(poses.len(), 0)?;
    for (i, actions) in poses.into_iter().enumerate() {
        let inner = lua.create_table_with_capacity(actions.len(), 0)?;
        for (j, action) in actions.into_iter().enumerate() {
            inner.raw_set(
                j + 1,
                crate::types::enums::enum_item(lua, "FacsActionUnit", action)?,
            )?;
        }
        outer.raw_set(i + 1, inner)?;
    }
    Outcome::ret(lua, outer)
}

fn get_facs_corrective_pose(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let actions = facs_actions_table(lua, &table_arg(a, 0)?)?;
    let pairs = with_mesh(lua, this, |m| m.get_facs_corrective_pose(&actions))?;
    facs_tables(lua, pairs)
}

fn set_facs_corrective_pose(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let actions = facs_actions_table(lua, &table_arg(a, 0)?)?;
    let pairs = facs_pairs(lua, &table_arg(a, 1)?, &table_arg(a, 2)?)?;
    with_mesh_mut(lua, this, |m| m.set_facs_corrective_pose(&actions, &pairs))?;
    Outcome::ret(lua, ())
}

pub(super) fn native(name: &str) -> Option<RawMethod> {
    Some(match name {
        "AddBone" => add_bone,
        "GetBoneByName" => get_bone_by_name,
        "GetBoneCFrame" => get_bone_cframe,
        "GetBoneIsVirtual" => get_bone_is_virtual,
        "GetBoneName" => get_bone_name,
        "GetBoneParent" => get_bone_parent,
        "GetBones" => get_bones,
        "GetFacsCorrectivePose" => get_facs_corrective_pose,
        "GetFacsCorrectivePoses" => get_facs_corrective_poses,
        "GetFacsPose" => get_facs_pose,
        "GetFacsPoses" => get_facs_poses,
        "GetVertexBoneWeights" => get_vertex_bone_weights,
        "GetVertexBones" => get_vertex_bones,
        "RemoveBone" => remove_bone,
        "SetBoneCFrame" => set_bone_cframe,
        "SetBoneIsVirtual" => set_bone_is_virtual,
        "SetBoneName" => set_bone_name,
        "SetBoneParent" => set_bone_parent,
        "SetFacsBonePose" => set_facs_bone_pose,
        "SetFacsCorrectivePose" => set_facs_corrective_pose,
        "SetFacsPose" => set_facs_pose,
        "SetVertexBoneWeights" => set_vertex_bone_weights,
        "SetVertexBones" => set_vertex_bones,
        _ => return None,
    })
}
