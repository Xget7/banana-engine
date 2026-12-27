//! Attachment axis methods and Constraint references (BE-132).
//!
//! `GetAxis`, `GetSecondaryAxis`, `SetAxis` and `SetSecondaryAxis` are the
//! deprecated accessors for the Attachment's `Axis` and `SecondaryAxis`
//! properties; they share the property setter's projection rules in
//! `api::properties::attachment`. `GetConstraints` returns a snapshot of
//! the Constraints holding this Attachment as Attachment0 or Attachment1.

use mlua::Lua;
use rook_dom::{DomError, InstanceId};
use rook_types::{Value, Vector3};

use crate::api::methods::{RawMethod, mutate, ret_instances};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::vector3_to_lua;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};

fn axis_value(lua: &Lua, this: InstanceId, name: &str) -> ApiResult<Outcome> {
    let v = with_world(lua, |w| {
        let c = w
            .dom
            .cframe_property(this, "CFrame")
            .unwrap_or(rook_types::CFrame::IDENTITY);
        if name == "Axis" {
            c.rotation.x_axis
        } else {
            c.rotation.y_axis
        }
    });
    Outcome::ret(lua, vector3_to_lua(Vector3(v)))
}

fn get_axis(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    axis_value(lua, this, "Axis")
}

fn get_secondary_axis(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    axis_value(lua, this, "SecondaryAxis")
}

fn set_axis_property(
    lua: &Lua,
    this: InstanceId,
    name: &'static str,
    v: Vector3,
) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        let value = Value::Vector3(v);
        if let Some(result) = crate::api::properties::attachment::set(w, this, name, &value) {
            result?;
        }
        Ok::<(), DomError>(())
    })?;
    Outcome::ret(lua, ())
}

fn set_axis(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let v = a.vector3(0)?;
    set_axis_property(lua, this, "Axis", v)
}

fn set_secondary_axis(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let v = a.vector3(0)?;
    set_axis_property(lua, this, "SecondaryAxis", v)
}

fn get_constraints(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let found = with_world(lua, |w| {
        let db = w.dom.database();
        let mut found: Vec<InstanceId> = w
            .dom
            .referrers(this)
            .iter()
            .filter(|(holder, p)| {
                !w.dom.is_destroyed(*holder)
                    && w.dom.is_a(*holder, "Constraint")
                    && matches!(db.property(*p).name, "Attachment0" | "Attachment1")
            })
            .map(|(holder, _)| *holder)
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    });
    ret_instances(lua, &found)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Attachment", "GetConstraints") => get_constraints,
        ("Attachment", "GetAxis") => get_axis,
        ("Attachment", "GetSecondaryAxis") => get_secondary_axis,
        ("Attachment", "SetAxis") => set_axis,
        ("Attachment", "SetSecondaryAxis") => set_secondary_axis,
        _ => return None,
    })
}
