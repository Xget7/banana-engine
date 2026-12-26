use mlua::{Lua, Value as LuaValue};
use rook_dom::{Dom, InstanceId};
use rook_reflection::database;
use rook_types::Value;

use crate::api::instance::instance_id;
use crate::api::methods::{RawMethod, mutate, ret_instances};
use crate::api::scripts::caller_is_core;
use crate::api::signal::LSignal;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::to_lua;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKind;
use crate::runtime::world::World;
use crate::types::instance_handle;

pub(crate) fn name_argument(a: &Args, i: usize) -> ApiResult<String> {
    if crate::runtime::ctx::args::type_name(a.get(i)) == "userdata" {
        return Ok("nil".into());
    }
    a.string(i)
}

pub(super) fn get_attribute(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let value = with_world(lua, |w| w.dom.attribute(this, &name).cloned());
    match value {
        Some(v) => Outcome::ret(lua, script_value(lua, v)?),
        None => Outcome::ret(lua, LuaValue::Nil),
    }
}

fn script_value(lua: &Lua, value: Value) -> mlua::Result<LuaValue> {
    match value {
        Value::Ref(_) | Value::RemoteRef(_) => {
            Ok(LuaValue::UserData(instance_handle::handle(lua, value)?))
        }
        _ => to_lua(lua, &value, None),
    }
}

/// Attribute names: up to 100 characters of letters, digits and
/// underscores, not starting with `RBX` (Confirmed: creator-docs
/// Instance:SetAttribute).
fn valid_attribute_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with("RBX")
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn reference_value(v: &LuaValue) -> Option<Value> {
    let LuaValue::UserData(u) = v else {
        return None;
    };
    instance_handle::value_of(u).or_else(|| instance_id(u).map(|id| Value::Ref(Some(id.to_ref()))))
}

fn same_target(dom: &Dom, id: InstanceId, name: &str, value: &Value) -> bool {
    let new = dom.attribute_target(value);
    new.is_some()
        && dom
            .attribute(id, name)
            .and_then(|v| dom.attribute_target(v))
            == new
}

pub(crate) fn attribute_value(v: &LuaValue) -> ApiResult<Option<Value>> {
    use crate::runtime::ctx::convert::datatype_value;
    Ok(match v {
        LuaValue::Nil => None,
        LuaValue::Boolean(b) => Some(Value::Bool(*b)),
        LuaValue::Integer(_) | LuaValue::Number(_) => Some(Value::Float64(
            crate::runtime::ctx::args::number_of(v).unwrap_or(0.0),
        )),
        LuaValue::String(s) => Some(Value::String(s.to_string_lossy())),
        LuaValue::Vector(v) => Some(Value::Vector3(
            crate::runtime::ctx::convert::from_lua_vector(*v),
        )),
        LuaValue::UserData(u) => {
            if let Ok(item) = u.borrow::<crate::types::enums::LEnumItem>() {
                return Ok(Some(Value::EnumItem {
                    enum_type: database().enum_info(item.enum_id).name.to_owned(),
                    value: item.value,
                }));
            }
            match datatype_value(u) {
                Some(
                    v @ (Value::UDim(_)
                    | Value::UDim2(_)
                    | Value::BrickColor(_)
                    | Value::Color3(_)
                    | Value::Vector2(_)
                    | Value::CFrame(_)
                    | Value::NumberSequence(_)
                    | Value::ColorSequence(_)
                    | Value::NumberRange(_)
                    | Value::Rect(_)
                    | Value::Font(_)),
                ) => Some(v),
                _ => {
                    return Err(ScriptError(format!(
                        "{} is not a supported attribute type",
                        crate::runtime::ctx::args::type_name(&LuaValue::UserData(u.clone()))
                    )));
                }
            }
        }
        other => {
            return Err(ScriptError(format!(
                "{} is not a supported attribute type",
                crate::runtime::ctx::args::type_name(other)
            )));
        }
    })
}

pub(super) fn set_attribute(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = name_argument(a, 0)?;
    if let Some(c) = name
        .chars()
        .find(|c| !c.is_ascii_alphanumeric() && *c != '_')
    {
        return Err(ScriptError(format!(
            "Attribute name contains illegal character '{c}' (\"{name}\")"
        )));
    }
    if !valid_attribute_name(&name) {
        return Err(ScriptError(format!(
            "Attribute name \"{name}\" is not valid"
        )));
    }
    match reference_value(a.get(1)) {
        Some(target) => mutate(lua, |w| {
            if same_target(&w.dom, this, &name, &target) {
                return Ok(());
            }
            w.dom.set_reference_attribute(this, &name, target)
        })?,
        None => {
            let value = attribute_value(a.get(1))?;
            mutate(lua, |w| w.dom.set_attribute(this, &name, value))?;
        }
    }
    Outcome::ret(lua, ())
}

pub(super) fn get_attributes(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let attrs: Vec<(String, Value)> = with_world(lua, |w| {
        w.dom
            .get(this)
            .map(|i| {
                i.attributes
                    .iter()
                    .map(|(k, v)| (k.to_owned(), v.clone()))
                    .collect()
            })
            .unwrap_or_default()
    });
    let t = lua.create_table()?;
    for (k, v) in attrs {
        t.raw_set(k, script_value(lua, v)?)?;
    }
    Outcome::ret(lua, t)
}

pub(super) fn attribute_changed_signal(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let name = name_argument(a, 0)?;
    Outcome::ret(
        lua,
        LSignal {
            instance: this,
            kind: SignalKind::Attribute(name),
        },
    )
}

pub(super) fn add_tag(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let tag = name_argument(a, 0)?;
    mutate(lua, |w| w.dom.add_tag(this, &tag))?;
    Outcome::ret(lua, ())
}

pub(super) fn remove_tag(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let tag = name_argument(a, 0)?;
    mutate(lua, |w| w.dom.remove_tag(this, &tag))?;
    Outcome::ret(lua, ())
}

pub(super) fn has_tag(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let tag = name_argument(a, 0)?;
    Outcome::ret(lua, with_world(lua, |w| w.dom.has_tag(this, &tag)))
}

pub(super) fn get_tags(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let tags = with_world(lua, |w| {
        w.dom
            .get(this)
            .map(|i| i.tags().to_vec())
            .unwrap_or_default()
    });
    Outcome::ret(lua, lua.create_sequence_from(tags)?)
}

#[derive(Clone, Copy)]
pub(super) enum NullTags {
    Nothing,
    False,
    Empty,
}

pub(super) fn collection_tag(
    lua: &Lua,
    service: InstanceId,
    a: &Args,
    method: fn(&Lua, InstanceId, &Args) -> ApiResult<Outcome>,
    null: NullTags,
) -> ApiResult<Outcome> {
    let names_an_instance = a.len() > 0
        && (matches!(a.get(0), LuaValue::Nil) || matches!(a.opt_instance(0), Ok(Some(_))));
    if !names_an_instance {
        return method(lua, service, a);
    }
    let rest = a.shifted(1);
    let Some(instance) = a.opt_instance(0)? else {
        return match null {
            NullTags::Empty => Outcome::ret(lua, lua.create_table()?),
            _ if rest.len() == 0 => Err(rest.missing(0)),
            NullTags::False => Outcome::ret(lua, false),
            NullTags::Nothing => Outcome::ret(lua, ()),
        };
    };
    method(lua, instance, &rest)
}

/// Every instance in the DataModel with `tag`.
pub(super) fn get_tagged(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let tag = name_argument(a, 0)?;
    let (mut found, core_gui) =
        with_world(lua, |w| (w.dom.tagged(&tag), w.dom.find_service("CoreGui")));
    if let Some(core_gui) = core_gui {
        let hidden = |w: &World, id| w.dom.is_ancestor_of(core_gui, id);
        if with_world(lua, |w| found.iter().any(|&id| hidden(w, id))) && !caller_is_core(lua) {
            with_world(lua, |w| found.retain(|&id| !hidden(w, id)));
        }
    }
    ret_instances(lua, &found)
}

/// `GetInstanceAddedSignal` (`added`) or `GetInstanceRemovedSignal`
/// (conformance case `signals/tag_signals`).
pub(super) fn tag_signal(lua: &Lua, a: &Args, added: bool) -> ApiResult<Outcome> {
    let tag = name_argument(a, 0)?;
    if tag.is_empty() {
        let method = if added { "Added" } else { "Removed" };
        return Err(ScriptError(format!(
            "Empty tag string provided to GetInstance{method}Signal"
        )));
    }
    let instance = with_world(lua, |w| w.dom.root());
    let kind = SignalKind::Tag { tag, added };
    Outcome::ret(lua, LSignal { instance, kind })
}

/// Every tag some instance in the DataModel has.
pub(super) fn get_all_tags(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let tags = with_world(lua, |w| w.dom.all_tags());
    Outcome::ret(lua, lua.create_sequence_from(tags)?)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Instance", "GetAttributeChangedSignal") => attribute_changed_signal,
        ("Instance", "GetAttribute") => get_attribute,
        ("Instance", "SetAttribute") => set_attribute,
        ("Instance", "GetAttributes") => get_attributes,
        ("Instance", "AddTag") => add_tag,
        ("Instance", "RemoveTag") => remove_tag,
        ("Instance", "HasTag") => has_tag,
        ("Instance", "GetTags") => get_tags,
        ("CollectionService", "AddTag") => {
            |l, t, a| collection_tag(l, t, a, add_tag, NullTags::Nothing)
        }
        ("CollectionService", "RemoveTag") => {
            |l, t, a| collection_tag(l, t, a, remove_tag, NullTags::Nothing)
        }
        ("CollectionService", "HasTag") => {
            |l, t, a| collection_tag(l, t, a, has_tag, NullTags::False)
        }
        ("CollectionService", "GetTags") => {
            |l, t, a| collection_tag(l, t, a, get_tags, NullTags::Empty)
        }
        ("CollectionService", "GetTagged") => get_tagged,
        ("CollectionService", "GetAllTags") => get_all_tags,
        ("CollectionService", "GetInstanceAddedSignal") => |l, _, a| tag_signal(l, a, true),
        ("CollectionService", "GetInstanceRemovedSignal") => |l, _, a| tag_signal(l, a, false),
        _ => return None,
    })
}
