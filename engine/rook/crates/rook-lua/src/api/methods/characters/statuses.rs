//! The deprecated Status model is the source of truth, including changes
//! scripts make directly to its BoolValues.

use mlua::{Lua, Value as LuaValue};
use rook_dom::{Dom, InstanceId};
use rook_types::Value;

use super::{ApiResult, Args, Outcome, RawMethod, SignalKey, fire, mutate, with_world};
use crate::types::enums::{item_name, named_item};

enum Operation {
    Add,
    Has,
    Remove,
}

pub(super) fn native(name: &str) -> Option<RawMethod> {
    Some(match name {
        "GetStatuses" => list,
        "AddStatus" => |l, h, a| status(l, h, a, false, Operation::Add),
        "AddCustomStatus" => |l, h, a| status(l, h, a, true, Operation::Add),
        "HasStatus" => |l, h, a| status(l, h, a, false, Operation::Has),
        "HasCustomStatus" => |l, h, a| status(l, h, a, true, Operation::Has),
        "RemoveStatus" => |l, h, a| status(l, h, a, false, Operation::Remove),
        "RemoveCustomStatus" => |l, h, a| status(l, h, a, true, Operation::Remove),
        _ => return None,
    })
}

fn entries(dom: &Dom, h: InstanceId) -> impl Iterator<Item = InstanceId> + '_ {
    dom.find_first_child_of_class(h, "Status")
        .into_iter()
        .flat_map(|model| dom.children(model).iter().copied())
        .filter(|&id| dom.is_a(id, "BoolValue"))
}

fn list(lua: &Lua, h: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let names = with_world(lua, |w| {
        entries(&w.dom, h)
            .map(|id| w.dom.name(id).to_owned())
            .collect::<Vec<_>>()
    });
    Outcome::ret(lua, lua.create_sequence_from(names)?)
}

fn status(lua: &Lua, h: InstanceId, a: &Args, custom: bool, op: Operation) -> ApiResult<Outcome> {
    let name = if custom {
        a.string(0)?
    } else if a.get(0).is_nil() {
        "Poison".to_owned()
    } else {
        item_name(lua, a.get(0), "Status")
            .ok_or_else(|| a.cast_error(0, "Status"))?
            .to_owned()
    };
    let existing = with_world(lua, |w| {
        entries(&w.dom, h).find(|&id| w.dom.name(id) == name)
    });
    let event = match (op, existing) {
        (Operation::Has, _) => return Outcome::ret(lua, existing.is_some()),
        (Operation::Add, None) => {
            mutate(lua, |w| {
                let dom = &mut w.dom;
                let model = match dom.find_first_child_of_class(h, "Status") {
                    Some(id) => id,
                    None => {
                        let id = dom.create_by_name("Status")?;
                        dom.set_parent(id, Some(h))?;
                        id
                    }
                };
                let id = dom.create_by_name("BoolValue")?;
                dom.set_name(id, name.clone())?;
                dom.set_property_by_name(id, "Value", Value::Bool(true))?;
                dom.set_parent(id, Some(model))
            })?;
            if custom {
                "CustomStatusAdded"
            } else {
                "StatusAdded"
            }
        }
        (Operation::Remove, Some(id)) => {
            mutate(lua, |w| w.dom.destroy(id))?;
            if custom {
                "CustomStatusRemoved"
            } else {
                "StatusRemoved"
            }
        }
        _ => return Outcome::ret(lua, false),
    };
    let payload = if custom {
        LuaValue::String(lua.create_string(name)?)
    } else {
        named_item(lua, "Status", &name)?
    };
    fire(lua, &SignalKey::event(h, event), &[payload]);
    Outcome::ret(lua, true)
}
