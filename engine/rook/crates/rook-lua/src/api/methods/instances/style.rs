//! Instance styling queries: GetStyled, GetStyledPropertyChangedSignal and
//! IsPropertyModified.

use crate::api::instance::{Member, find_member, readable_property};
use crate::api::methods::RawMethod;
use crate::api::signal::LSignal;
use crate::interface_area::INTERFACE;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKind;
use rook_dom::InstanceId;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Instance", "GetStyled") => get_styled,
        ("Instance", "GetStyledPropertyChangedSignal") => styled_property_changed_signal,
        ("Instance", "IsPropertyModified") => is_property_modified,
        _ => return None,
    })
}

/// The pseudo-instance a selector names under `owner`, or `None` if no
/// rule made it. Only a class name (with or without the `::` prefix) is a
/// pseudo-instance selector in Rook's StyleRule grammar.
fn pseudo_instance(
    lua: &mlua::Lua,
    owner: InstanceId,
    selector: &str,
) -> ApiResult<Option<InstanceId>> {
    let class = selector.trim();
    let class = class.strip_prefix("::").unwrap_or(class).trim();
    if !rook_reflection::database().class_is_a(class, "UIComponent") {
        return Err(ScriptError(format!("Invalid selector: {selector}")));
    }
    Ok(with_world(lua, |w| {
        w.area[INTERFACE].styles.pseudo_of(owner, class)
    }))
}

fn read_styled_property(lua: &mlua::Lua, id: InstanceId, name: &str) -> ApiResult<Outcome> {
    if matches!(name, "ClassName" | "className") {
        let class = with_world(lua, |w| w.dom.class_name(id).to_owned());
        return Outcome::ret(lua, class);
    }
    let Some((_, property)) = readable_property(lua, id, name)? else {
        return Err(ScriptError(format!(
            "GetStyled(): No such property named `{name}`"
        )));
    };
    let value = crate::api::instance::read_property(lua, id, property)?;
    Outcome::ret(lua, value)
}

/// Confirmed: creator-docs Instance:GetStyled. Pending StyleSheet changes
/// apply before the value is read so a rule set earlier in the same tick
/// is visible. `selector` names a pseudo-instance under `this`.
fn get_styled(lua: &mlua::Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let selector = a.opt_string(1)?;
    crate::styles::restyle_now(lua)?;
    match selector {
        Some(selector) => match pseudo_instance(lua, this, &selector)? {
            Some(target) => read_styled_property(lua, target, &name),
            None => Outcome::ret(lua, mlua::Value::Nil),
        },
        None => read_styled_property(lua, this, &name),
    }
}

fn styled_property_changed_signal(
    lua: &mlua::Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let pid = stored_property(lua, this, &name)?
        .ok_or_else(|| ScriptError(format!("{name} is not a valid property name.")))?;
    with_world(lua, |w| w.area[INTERFACE].styles.watch(&w.dom, this, pid));
    Outcome::ret(
        lua,
        LSignal {
            instance: this,
            kind: SignalKind::StyledProperty(pid),
        },
    )
}

/// Confirmed: creator-docs Instance:IsPropertyModified. Loaded values and
/// explicit script writes count; a value only styling applied does not.
fn is_property_modified(lua: &mlua::Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let pid = stored_property(lua, this, &name)?.ok_or_else(|| {
        let class = with_world(lua, |w| w.dom.class_name(this).to_owned());
        ScriptError(if fixed_property(lua, this, &name) {
            format!("Invalid argument to IsPropertyModified(): {class}.{name} is read-only")
        } else {
            format!(
                "Invalid argument to IsPropertyModified(): Class {class} has no property named `{name}`"
            )
        })
    })?;
    let modified = with_world(lua, |w| {
        w.area[INTERFACE]
            .styles
            .is_modified(&w.dom, &w.styled, this, pid)
    });
    Outcome::ret(lua, modified)
}

fn fixed_property(lua: &mlua::Lua, this: InstanceId, name: &str) -> bool {
    matches!(
        find_member(lua, this, name, false).0,
        Some(Member::Untyped {
            read_only: true,
            ..
        })
    )
}

fn stored_property(
    lua: &mlua::Lua,
    this: InstanceId,
    property: &str,
) -> ApiResult<Option<rook_reflection::PropertyId>> {
    let Some((pid, canonical)) = readable_property(lua, this, property)? else {
        return Ok(None);
    };
    Ok(Some(with_world(lua, |w| {
        crate::api::properties::stored_property(w, this, canonical).unwrap_or(pid)
    })))
}
