//! StyleRules' properties (see `crate::styles` for how they apply).

use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;
use rustc_hash::FxHashSet;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("StyleRule", "SetProperties") => set_properties,
        ("StyleRule", "SetProperty") => set_property,
        ("StyleRule", "GetProperties") => get_properties,
        ("StyleBase", "GetStyleRules") => get_style_rules,
        ("StyleBase", "InsertStyleRule") => insert_style_rule,
        ("StyleBase", "SetStyleRules") => set_style_rules,
        ("StyleQuery", "GetCondition") => get_condition,
        ("StyleQuery", "GetConditions") => get_conditions,
        ("StyleQuery", "SetCondition") => set_condition,
        ("StyleQuery", "SetConditions") => set_conditions,
        ("StyleRule", "GetProperty") => get_property,
        ("StyleRule", "GetDefaultPropertyTransition") => get_default_property_transition,
        ("StyleRule", "GetPropertyTransitions") => get_property_transitions,
        ("StyleRule", "SetDefaultPropertyTransition") => set_default_property_transition,
        ("StyleRule", "SetPropertyTransition") => set_property_transition,
        ("StyleRule", "SetPropertyTransitions") => set_property_transitions,
        ("StyleSheet", "GetDerives") => get_derives,
        ("StyleSheet", "SetDerives") => set_derives,
        ("Instance", "ResetPropertyToDefault") => reset_property,
        _ => return None,
    })
}

fn live_style_rule(lua: &Lua, rule: InstanceId) -> bool {
    with_world(lua, |w| {
        w.dom.is_a(rule, "StyleRule") && w.dom.get(rule).is_some() && !w.dom.is_destroyed(rule)
    })
}

fn direct_style_rules(lua: &Lua, this: InstanceId) -> Vec<InstanceId> {
    with_world(lua, |w| {
        w.dom
            .children(this)
            .iter()
            .copied()
            .filter(|&child| {
                w.dom.class_name(child) == "StyleRule"
                    && w.dom.get(child).is_some()
                    && !w.dom.is_destroyed(child)
            })
            .collect()
    })
}

fn validate_rule_target(
    lua: &Lua,
    this: InstanceId,
    rule: InstanceId,
    message: &str,
) -> ApiResult<()> {
    if !live_style_rule(lua, rule) {
        return Err(ScriptError(message.into()));
    }
    if rule == this {
        return Err(ScriptError("A StyleRule cannot contain itself".into()));
    }
    if with_world(lua, |w| w.dom.is_ancestor_of(rule, this)) {
        return Err(ScriptError(
            "A StyleRule cannot be moved into its descendant".into(),
        ));
    }
    Ok(())
}

fn get_style_rules(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let rules = direct_style_rules(lua, this);
    crate::api::methods::ret_instances(lua, &rules)
}

fn insert_style_rule(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let rule = a.object(0)?.ok_or_else(|| a.missing(0))?;
    validate_rule_target(lua, this, rule, "InsertStyleRule expects a live StyleRule")?;
    let explicit = match a.get(1) {
        LuaValue::Nil => None,
        _ => Some(rook_types::int32(a.number(1)?)),
    };
    let priority = match explicit {
        Some(priority) => priority,
        None => {
            let max = direct_style_rules(lua, this)
                .into_iter()
                .map(|child| with_world(lua, |w| w.dom.number_property(child, "Priority")))
                .map(|priority| priority.unwrap_or(0.0) as i64)
                .max();
            max.map_or(0, |max| {
                max.saturating_add(1)
                    .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
            })
        }
    };
    super::mutate(lua, |w| {
        // Reparent even when it already belongs here so insertion moves it
        // to the end of the child order.
        w.dom.set_parent(rule, None)?;
        w.dom.set_parent(rule, Some(this))?;
        w.dom
            .set_property_by_name(rule, "Priority", Value::Int32(priority))?;
        Ok(())
    })?;
    with_world(lua, |w| w.styles.invalidate());
    crate::styles::restyle_now(lua)?;
    fire(lua, &SignalKey::event(this, "StyleRulesChanged"), &[]);
    Outcome::ret(lua, ())
}

fn set_style_rules(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let rules = a.instances(0)?;
    let mut seen = FxHashSet::default();
    for &rule in &rules {
        validate_rule_target(
            lua,
            this,
            rule,
            "SetStyleRules expects an array of live StyleRule instances",
        )?;
        if !seen.insert(rule) {
            return Err(ScriptError(
                "SetStyleRules expects an array of unique StyleRule instances".into(),
            ));
        }
    }
    super::mutate(lua, |w| {
        let old: Vec<InstanceId> = w
            .dom
            .children(this)
            .iter()
            .copied()
            .filter(|&child| w.dom.class_name(child) == "StyleRule")
            .collect();
        for child in old {
            w.dom.set_parent(child, None)?;
        }
        for (index, &rule) in rules.iter().enumerate() {
            w.dom.set_parent(rule, Some(this))?;
            w.dom.set_property_by_name(
                rule,
                "Priority",
                Value::Int32(i32::try_from(index).unwrap_or(i32::MAX)),
            )?;
        }
        Ok(())
    })?;
    with_world(lua, |w| w.styles.invalidate());
    crate::styles::restyle_now(lua)?;
    fire(lua, &SignalKey::event(this, "StyleRulesChanged"), &[]);
    Outcome::ret(lua, ())
}

fn get_condition(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let condition = with_world(lua, |w| {
        w.styles
            .conditions
            .get(&this)
            .and_then(|conditions| conditions.get(name.as_str()).copied())
    });
    match condition {
        Some(condition) => Outcome::ret(lua, crate::styles::conditions::to_lua(lua, &condition)?),
        None => Outcome::ret(lua, LuaValue::Nil),
    }
}

fn get_conditions(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let entries: Vec<(&'static str, crate::styles::conditions::Condition)> = with_world(lua, |w| {
        w.styles
            .conditions
            .get(&this)
            .map(|conditions| conditions.iter().map(|(k, v)| (*k, *v)).collect())
            .unwrap_or_default()
    });
    let copy = lua.create_table()?;
    for (name, condition) in entries {
        copy.raw_set(name, crate::styles::conditions::to_lua(lua, &condition)?)?;
    }
    Outcome::ret(lua, copy)
}

fn set_condition(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    if let Some((key, condition)) = crate::styles::conditions::parse(&name, a.get(1)) {
        with_world(lua, |w| {
            w.styles
                .conditions
                .entry(this)
                .or_default()
                .insert(key, condition);
        });
        with_world(lua, |w| w.styles.invalidate());
        crate::styles::restyle_now(lua)?;
    }
    Outcome::ret(lua, ())
}

fn set_conditions(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let LuaValue::Table(given) = a.get(0) else {
        return Err(a.wrong(0, "table"));
    };
    let mut parsed = Vec::new();
    for pair in given.clone().pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair?;
        let LuaValue::String(name) = key else {
            continue;
        };
        if let Some(entry) = crate::styles::conditions::parse(&name.to_string_lossy(), &value) {
            parsed.push(entry);
        }
    }
    if !parsed.is_empty() {
        with_world(lua, |w| {
            let conditions = w.styles.conditions.entry(this).or_default();
            for (key, condition) in parsed {
                conditions.insert(key, condition);
            }
        });
        with_world(lua, |w| w.styles.invalidate());
        crate::styles::restyle_now(lua)?;
    }
    Outcome::ret(lua, ())
}

/// The rule's own table of properties, made when first set.
fn table_of(lua: &Lua, rule: InstanceId) -> mlua::Result<Table> {
    let found = with_world(lua, |w| {
        w.styles
            .properties
            .get(&rule)
            .map(|k| lua.registry_value::<Table>(k))
    });
    if let Some(t) = found {
        return t;
    }
    let t = lua.create_table()?;
    let key = lua.create_registry_value(t.clone())?;
    with_world(lua, |w| w.styles.properties.insert(rule, key));
    Ok(t)
}

/// Replaces every property the rule sets (creator-docs
/// StyleRule:SetProperties).
fn set_properties(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let LuaValue::Table(given) = a.get(0) else {
        return Err(a.wrong(0, "table"));
    };
    let t = lua.create_table()?;
    for pair in given.clone().pairs::<String, LuaValue>() {
        let (k, v) = pair?;
        t.raw_set(k, v)?;
    }
    let key = lua.create_registry_value(t)?;
    with_world(lua, |w| w.styles.properties.insert(this, key));
    rule_changed(lua, this)
}

fn set_property(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    table_of(lua, this)?.raw_set(name, a.get(1).clone())?;
    rule_changed(lua, this)
}

/// A linked rule can change several times before the next frame. Apply
/// each write so observers see every new value, including removal. An
/// unparented rule cannot affect a tree until it joins a sheet.
fn rule_changed(lua: &Lua, rule: InstanceId) -> ApiResult<Outcome> {
    if with_world(lua, |w| w.dom.parent(rule).is_some()) {
        with_world(lua, |w| w.styles.invalidate());
        crate::styles::restyle_now(lua)?;
    }
    Outcome::ret(lua, ())
}

fn get_properties(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let copy = lua.create_table()?;
    for pair in table_of(lua, this)?.pairs::<LuaValue, LuaValue>() {
        let (k, v) = pair?;
        copy.raw_set(k, v)?;
    }
    Outcome::ret(lua, copy)
}

fn get_property(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    Outcome::ret(lua, table_of(lua, this)?.raw_get::<LuaValue>(name)?)
}

fn transition_table_of(lua: &Lua, rule: InstanceId) -> mlua::Result<Table> {
    let found = with_world(lua, |w| {
        w.styles
            .transitions
            .get(&rule)
            .map(|k| lua.registry_value::<Table>(k))
    });
    if let Some(t) = found {
        return t;
    }
    let t = lua.create_table()?;
    let key = lua.create_registry_value(t.clone())?;
    with_world(lua, |w| w.styles.transitions.insert(rule, key));
    Ok(t)
}

fn parse_transition_value(method: &str, value: &LuaValue) -> ApiResult<Option<LuaValue>> {
    match value {
        LuaValue::Nil => Ok(None),
        LuaValue::UserData(ud) => {
            if ud.borrow::<crate::types::tween_info::LTweenInfo>().is_ok() {
                Ok(Some(value.clone()))
            } else {
                Err(ScriptError(format!(
                    "{method} expects a TweenInfo, $token string, or nil"
                )))
            }
        }
        LuaValue::String(s) => {
            let text = s.to_string_lossy();
            if text == "$" {
                return Err(ScriptError("Transition token cannot be empty".into()));
            }
            if !text.starts_with('$') {
                return Err(ScriptError("Transition token must start with $".into()));
            }
            Ok(Some(value.clone()))
        }
        _ => Err(ScriptError(format!(
            "{method} expects a TweenInfo, $token string, or nil"
        ))),
    }
}

fn rule_transitions_changed(lua: &Lua, rule: InstanceId) -> ApiResult<Outcome> {
    if with_world(lua, |w| w.dom.parent(rule).is_some()) {
        with_world(lua, |w| w.styles.invalidate());
        crate::styles::restyle_now(lua)?;
    }
    Outcome::ret(lua, ())
}

fn get_default_property_transition(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let table = transition_table_of(lua, this)?;
    Outcome::ret(lua, table.raw_get::<LuaValue>("*")?)
}

fn get_property_transitions(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let source = transition_table_of(lua, this)?;
    let copy = lua.create_table()?;
    for pair in source.pairs::<LuaValue, LuaValue>() {
        let (k, v) = pair?;
        copy.raw_set(k, v)?;
    }
    Outcome::ret(lua, copy)
}

fn set_property_transition(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let property = a.string(0)?;
    if property.is_empty() {
        return Err(ScriptError("Property name cannot be empty".into()));
    }
    let value = parse_transition_value("SetPropertyTransition", a.get(1))?;
    let table = transition_table_of(lua, this)?;
    match value {
        Some(value) => table.raw_set(property, value)?,
        None => table.raw_set(property, LuaValue::Nil)?,
    }
    rule_transitions_changed(lua, this)
}

fn set_default_property_transition(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let value = parse_transition_value("SetDefaultPropertyTransition", a.get(0))?;
    let table = transition_table_of(lua, this)?;
    match value {
        Some(value) => table.raw_set("*", value)?,
        None => table.raw_set("*", LuaValue::Nil)?,
    }
    rule_transitions_changed(lua, this)
}

fn set_property_transitions(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let LuaValue::Table(given) = a.get(0) else {
        return Err(a.wrong(0, "table"));
    };
    let mut entries = Vec::new();
    for pair in given.clone().pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair?;
        let LuaValue::String(property) = key else {
            return Err(ScriptError(
                "SetPropertyTransitions expects property names to be strings".into(),
            ));
        };
        let property = property.to_string_lossy();
        if property.is_empty() {
            return Err(ScriptError("Property name cannot be empty".into()));
        }
        if let Some(value) = parse_transition_value("SetPropertyTransitions", &value)? {
            entries.push((property, value));
        }
    }
    let table = lua.create_table()?;
    for (property, value) in entries {
        table.raw_set(property, value)?;
    }
    let key = lua.create_registry_value(table)?;
    with_world(lua, |w| w.styles.transitions.insert(this, key));
    rule_transitions_changed(lua, this)
}

/// The live StyleSheets this sheet's StyleDerive children point at, in
/// child order.
fn get_derives(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let derives = with_world(lua, |w| {
        let mut out = Vec::new();
        for &child in w.dom.children(this) {
            if w.dom.class_name(child) != "StyleDerive" {
                continue;
            }
            if let Some(sheet) = w.dom.ref_property(child, "StyleSheet")
                && w.dom.is_a(sheet, "StyleSheet")
                && !w.dom.is_destroyed(sheet)
                && w.dom.get(sheet).is_some()
            {
                out.push(sheet);
            }
        }
        out
    });
    crate::api::methods::ret_instances(lua, &derives)
}

/// Replace this sheet's StyleDerive children with one per given sheet,
/// higher priority for earlier entries (creator-docs
/// StyleSheet:SetDerives).
fn set_derives(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let derives = a.instances(0)?;
    for &sheet in &derives {
        if sheet == this {
            return Err(ScriptError("A StyleSheet cannot derive from itself".into()));
        }
        let valid = with_world(lua, |w| {
            w.dom.is_a(sheet, "StyleSheet")
                && w.dom.get(sheet).is_some()
                && !w.dom.is_destroyed(sheet)
        });
        if !valid {
            return Err(ScriptError(
                "SetDerives expects an array of live StyleSheet instances".into(),
            ));
        }
    }
    super::mutate(lua, |w| {
        let old: Vec<InstanceId> = w
            .dom
            .children(this)
            .iter()
            .copied()
            .filter(|&c| w.dom.class_name(c) == "StyleDerive")
            .collect();
        for child in old {
            w.dom.destroy(child)?;
        }
        let count = derives.len();
        for (index, &sheet) in derives.iter().enumerate() {
            let child = w.dom.create_by_name("StyleDerive")?;
            w.dom
                .set_property_by_name(child, "StyleSheet", Value::Ref(Some(sheet.to_ref())))?;
            w.dom.set_property_by_name(
                child,
                "Priority",
                Value::Int32(count.saturating_sub(index + 1) as i32),
            )?;
            w.dom.set_parent(child, Some(this))?;
        }
        Ok(())
    })?;
    with_world(lua, |w| w.styles.invalidate());
    crate::styles::restyle_now(lua)?;
    Outcome::ret(lua, ())
}

/// Confirmed: creator-docs Instance:ResetPropertyToDefault. The property
/// is unset, so styles may set it again: React clears a hover color this
/// way, and the row's StyleSheet value must come back at once.
fn reset_property(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let (canonical, stored) = crate::api::instance::reset_target(lua, this, &name)?;
    match canonical {
        "Parent" => crate::runtime::removal::set_parent(lua, this, None)?,
        "Name" => super::mutate(lua, |w| {
            w.styles.clear_explicit(this, stored);
            w.dom.set_name(this, w.dom.class_name(this).to_owned())
        })?,
        _ => {
            let loadstring_reset = canonical == "LoadStringEnabled"
                && with_world(lua, |w| w.dom.is_a(this, "ServerScriptService"));
            if loadstring_reset {
                crate::api::globals::set_loadstring(lua, false)?;
            }
            with_world(lua, |w| w.styles.reset_property(this, stored));
            crate::styles::restyle_now(lua)?;
            if loadstring_reset {
                let enabled = with_world(lua, |w| {
                    !w.is_client
                        && w.dom
                            .bool_property(this, "LoadStringEnabled")
                            .unwrap_or(false)
                });
                crate::api::globals::set_loadstring(lua, enabled)?;
            }
        }
    }
    Outcome::ret(lua, ())
}
