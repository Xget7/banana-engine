//! Styling a tree: the rules its sheets hold, which instances each one
//! matches, and the values that win.

use super::*;
use crate::interface_area::INTERFACE;
use crate::runtime::signal::SignalKey;
use rook_reflection::PropertyType;

struct Rule {
    id: InstanceId,
    priority: i64,
    chains: Rc<Vec<Chain>>,
}

/// Style what changed since the last call. Signals are dispatched once by
/// the caller after the whole restyle, not by each property write inside it.
pub(crate) fn restyle(lua: &Lua) -> mlua::Result<()> {
    let previous = with_world(lua, |w| std::mem::replace(&mut w.suppress_signals, true));
    let result = restyle_inner(lua);
    with_world(lua, |w| w.suppress_signals = previous);
    result
}

fn restyle_inner(lua: &Lua) -> mlua::Result<()> {
    let work = with_world(lua, |w| {
        let s = &mut w.area[INTERFACE].styles;
        let dom = &w.dom;
        s.note_changes(dom);
        if !s.scanned {
            s.scanned = true;
            s.all = true;
            let root = dom.root();
            for d in dom.descendants(root) {
                match dom.class_name(d) {
                    "StyleLink" => s.links.insert(d),
                    "StyleQuery" => s.queries.insert(d),
                    _ => false,
                };
            }
        }
        if !s.running.is_empty() {
            let active: Vec<InstanceId> = s.running.keys().map(|&(id, _)| id).collect();
            s.pending.extend(active);
        }
        if !s.all && s.pending.is_empty() {
            return None;
        }
        s.links
            .retain(|&l| dom.get(l).is_some_and(|_| !dom.is_destroyed(l)));
        let all = std::mem::take(&mut s.all);
        let pending: Vec<InstanceId> = s.pending.drain().collect();
        let links: Vec<(InstanceId, InstanceId)> = s
            .links
            .iter()
            .filter_map(|&l| Some((dom.parent(l)?, dom.ref_property(l, "StyleSheet")?)))
            .collect();
        Some((all, pending, links))
    });
    let Some((all, pending, links)) = work else {
        return Ok(());
    };
    // Confirmed: creator-docs "UI styling" (only one StyleSheet applies to
    // a given tree). Inference: where links nest, the nearest one does, so
    // CoreGui's own link doesn't undo the chat's.
    let scopes: FxHashSet<InstanceId> = links.iter().map(|&(scope, _)| scope).collect();
    // A moved tree or a removed StyleLink may now have no scope at all.
    // Include pseudo owners with no directly styled properties.
    let unlinked = with_world(lua, |w| {
        let mut ids = FxHashSet::default();
        ids.extend(w.styled.0.keys().copied());
        ids.extend(w.area[INTERFACE].styles.pseudo.keys().map(|(id, _)| *id));
        ids.extend(w.area[INTERFACE].styles.given.keys().copied());
        ids.extend(w.area[INTERFACE].styles.reached.iter().copied());
        ids.retain(|&id| !w.dom.is_destroyed(id) && nearest_scope(&w.dom, &scopes, id).is_none());
        ids
    });
    for id in unlinked {
        style_one(lua, id, &[], &[], id, all)?;
    }
    for (scope, sheet) in links {
        let tops: Vec<InstanceId> = if all {
            vec![scope]
        } else {
            with_world(lua, |w| {
                pending
                    .iter()
                    .copied()
                    .filter(|&p| p == scope || w.dom.is_ancestor_of(scope, p))
                    .collect()
            })
        };
        if tops.is_empty() {
            continue;
        }
        let sheets = sheet_chain(lua, sheet);
        let rules = rules_of(lua, &sheets);
        for top in tops {
            let targets = with_world(lua, |w| {
                let mut all = vec![top];
                all.extend(w.dom.descendants(top));
                all.retain(|&id| nearest_scope(&w.dom, &scopes, id) == Some(scope));
                all
            });
            for id in targets {
                style_one(lua, scope, &sheets, &rules, id, all)?;
            }
        }
    }
    Ok(())
}

/// The nearest of `scopes` at or above `id`.
fn nearest_scope(dom: &Dom, scopes: &FxHashSet<InstanceId>, id: InstanceId) -> Option<InstanceId> {
    let mut at = Some(id);
    while let Some(i) = at {
        if scopes.contains(&i) {
            return Some(i);
        }
        at = dom.parent(i);
    }
    None
}

/// A sheet and those it derives from, nearest first.
fn sheet_chain(lua: &Lua, sheet: InstanceId) -> Vec<InstanceId> {
    with_world(lua, |w| {
        let mut out = vec![sheet];
        let mut i = 0;
        while i < out.len() && out.len() < 32 {
            let mut derives: Vec<(i64, usize, InstanceId)> = w
                .dom
                .children(out[i])
                .iter()
                .copied()
                .enumerate()
                .filter(|(_, c)| w.dom.class_name(*c) == "StyleDerive")
                .map(|(order, c)| {
                    let priority = w.dom.number_property(c, "Priority").unwrap_or(0.0) as i64;
                    (priority, order, c)
                })
                .collect();
            derives.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            let derived: Vec<InstanceId> = derives
                .into_iter()
                .filter_map(|(_, _, c)| w.dom.ref_property(c, "StyleSheet"))
                .filter(|s| !out.contains(s))
                .collect();
            out.extend(derived);
            i += 1;
        }
        out
    })
}

/// The rules of `sheets`, least precedence first: derived sheets' before
/// the sheet's own, each in child order, then by priority.
fn rules_of(lua: &Lua, sheets: &[InstanceId]) -> Vec<Rule> {
    with_world(lua, |w| {
        let mut rules = Vec::new();
        for &sheet in sheets.iter().rev() {
            for &c in w.dom.children(sheet) {
                if w.dom.class_name(c) != "StyleRule"
                    || w.area[INTERFACE].styles.unlisted.contains(&c)
                {
                    continue;
                }
                let text = w.dom.string_property(c, "Selector").unwrap_or_default();
                let chains = match w.area[INTERFACE].styles.parsed.get(&c) {
                    Some((t, p)) if *t == text => p.clone(),
                    _ => {
                        let p = Rc::new(selector::parse(&text));
                        w.area[INTERFACE].styles.parsed.insert(c, (text, p.clone()));
                        p
                    }
                };
                let priority = w.dom.number_property(c, "Priority").unwrap_or(0.0) as i64;
                rules.push(Rule {
                    id: c,
                    priority,
                    chains,
                });
            }
        }
        rules.sort_by_key(|r| r.priority);
        rules
    })
}

/// Which rules match `id` itself, and which style a pseudo-instance of
/// it (by class), least precedence first.
fn matching(
    w: &crate::runtime::world::World,
    scope: InstanceId,
    rules: &[Rule],
    id: InstanceId,
) -> (Vec<InstanceId>, Vec<(String, InstanceId)>) {
    let dom = &w.dom;
    let query = |host: InstanceId, name: &str| super::query_matches(w, host, name);
    let mut own = Vec::new();
    let mut pseudo = Vec::new();
    for rule in rules {
        for chain in rule.chains.iter() {
            if !selector::matches(dom, scope, id, chain, &query) {
                continue;
            }
            match &chain.pseudo {
                Some(class) => pseudo.push((class.clone(), rule.id)),
                None => own.push(rule.id),
            }
            break;
        }
    }
    (own, pseudo)
}

fn style_one(
    lua: &Lua,
    scope: InstanceId,
    sheets: &[InstanceId],
    rules: &[Rule],
    id: InstanceId,
    reapplied: bool,
) -> mlua::Result<()> {
    // A pseudo-instance's values come from its owner's rules; styling it as
    // an object of its own would reset them.
    let pseudo_child = with_world(lua, |w| {
        w.dom.parent(id).is_some_and(|owner| {
            let key = (owner, w.dom.class_name(id).to_owned());
            w.area[INTERFACE].styles.pseudo.get(&key) == Some(&id)
        })
    });
    if pseudo_child {
        return Ok(());
    }
    let (own, pseudo) = with_world(lua, |w| {
        if !w.dom.is_a(id, "GuiObject") && !w.dom.is_a(id, "UIComponent") {
            return (Vec::new(), Vec::new());
        }
        let arrives_at_no_rules = !reapplied
            && rules.is_empty()
            && !w.area[INTERFACE].styles.reached.contains(&id)
            && w.area[INTERFACE].styles.has_moved(&w.dom, id);
        if sheets.is_empty() || arrives_at_no_rules {
            w.area[INTERFACE].styles.reached.remove(&id);
        } else {
            w.area[INTERFACE].styles.reached.insert(id);
        }
        matching(w, scope, rules, id)
    });
    let merged_style = merged(lua, sheets, &own)?;
    let changed = apply(lua, id, merged_style, false);
    with_world(lua, |w| {
        let key = SignalKey::event(id, "StyledPropertiesChanged");
        let arrived = w.area[INTERFACE].styles.has_moved(&w.dom, id)
            && (w.area[INTERFACE].styles.reached.contains(&id) || sheets.is_empty());
        if w.signals.has_connections(&key) && (changed || reapplied || arrived) {
            w.area[INTERFACE].styles.restyled.insert(id);
        }
    });
    let mut wanted: FxHashMap<String, Vec<InstanceId>> = FxHashMap::default();
    for (class, rule) in pseudo {
        wanted.entry(class).or_default().push(rule);
    }
    // Pseudo-instances no rule asks for any more go.
    let stale: Vec<(String, InstanceId)> = with_world(lua, |w| {
        w.area[INTERFACE]
            .styles
            .pseudo
            .iter()
            .filter(|((owner, class), _)| *owner == id && !wanted.contains_key(class))
            .map(|((_, class), child)| (class.clone(), *child))
            .collect()
    });
    for (class, child) in stale {
        with_world(lua, |w| {
            w.area[INTERFACE].styles.pseudo.remove(&(id, class))
        });
        crate::runtime::removal::destroy(lua, child).ok();
    }
    for (class, rule_ids) in wanted {
        if !rook_reflection::database().class_is_a(&class, "UIComponent") {
            continue;
        }
        let existing = with_world(lua, |w| {
            w.area[INTERFACE]
                .styles
                .pseudo
                .get(&(id, class.clone()))
                .copied()
        });
        let child = match existing {
            Some(c) => c,
            None => {
                let made = crate::api::methods::mutate(lua, |w| {
                    let c = w.dom.create_by_name(&class)?;
                    w.dom.set_name(c, class.clone())?;
                    w.dom.set_parent(c, Some(id))?;
                    Ok(c)
                });
                let Ok(c) = made else {
                    continue;
                };
                with_world(lua, |w| {
                    w.area[INTERFACE]
                        .styles
                        .pseudo
                        .insert((id, class.clone()), c)
                });
                c
            }
        };
        let merged_style = merged(lua, sheets, &rule_ids)?;
        apply(lua, child, merged_style, true);
    }
    Ok(())
}

struct Merged {
    values: Vec<(String, LuaValue)>,
    transitions: transition::Transitions,
}

/// The properties and transitions `rules` set, later ones winning, tokens
/// resolved.
fn merged(lua: &Lua, sheets: &[InstanceId], rules: &[InstanceId]) -> mlua::Result<Merged> {
    let mut values: Vec<(String, LuaValue)> = Vec::new();
    let mut transitions = transition::Transitions::default();
    for &rule in rules {
        let table: Option<Table> = with_world(lua, |w| {
            w.area[INTERFACE]
                .styles
                .properties
                .get(&rule)
                .map(|k| lua.registry_value::<Table>(k))
        })
        .transpose()?;
        if let Some(table) = table {
            for pair in table.pairs::<String, LuaValue>() {
                let (name, value) = pair?;
                let Some(value) = resolve(lua, sheets, value)? else {
                    continue;
                };
                match values.iter_mut().find(|(n, _)| *n == name) {
                    Some(slot) => slot.1 = value,
                    None => values.push((name, value)),
                }
            }
        }
        for (name, spec) in transition::rule_transitions(lua, rule)? {
            transitions.insert(name, spec);
        }
    }
    Ok(Merged {
        values,
        transitions,
    })
}

/// A `$Name` token's value from the sheets' attributes; other values as
/// they are. `None`: no sheet has the token.
fn resolve(lua: &Lua, sheets: &[InstanceId], value: LuaValue) -> mlua::Result<Option<LuaValue>> {
    let LuaValue::String(s) = &value else {
        return Ok(Some(value));
    };
    let text = s.to_string_lossy();
    let Some(token) = text.strip_prefix('$') else {
        return Ok(Some(value));
    };
    let found = with_world(lua, |w| {
        sheets.iter().find_map(|&sheet| {
            w.dom
                .get(sheet)
                .and_then(|i| i.attributes.get(token).cloned())
        })
    });
    found
        .map(|v| crate::runtime::ctx::convert::to_lua(lua, &v, None))
        .transpose()
}

fn quietly<R>(lua: &Lua, id: InstanceId, property: PropertyId, write: impl FnOnce() -> R) -> R {
    let start = with_world(lua, |w| w.dom.journal().end());
    let written = write();
    with_world(lua, |w| {
        if w.area[INTERFACE].styles.loud != Some((id, property)) {
            let end = w.dom.journal().end();
            w.area[INTERFACE].styles.quiet.extend(start..end);
        }
    });
    written
}

fn write_converted(lua: &Lua, id: InstanceId, name: &str, value: &Value, ty: PropertyType) -> bool {
    let enum_id = match ty {
        PropertyType::Enum(e) => Some(e),
        PropertyType::Value(_) => None,
    };
    let Ok(converted) = crate::runtime::ctx::convert::to_lua(lua, value, enum_id) else {
        return false;
    };
    matches!(
        crate::api::instance::write_property(lua, id, name, &converted),
        Ok(Ok(()))
    )
}

/// Set the styled values on `id` where it hasn't set them itself (`own`:
/// a pseudo-instance styles made, all of whose properties are styles'),
/// animating changes that have a transition, and return properties styles
/// no longer set to their defaults. Values a property can't take are skipped.
fn apply(lua: &Lua, id: InstanceId, merged: Merged, own: bool) -> bool {
    let Merged {
        values,
        transitions,
    } = merged;
    let before = with_world(lua, |w| w.styled.0.remove(&id).unwrap_or_default());
    let now_time = with_world(lua, |w| w.scheduler.now());
    let mut now = FxHashSet::default();
    let mut given: Vec<(PropertyId, Value)> = Vec::new();
    for (name, value) in values {
        let Some(name) = crate::api::instance::style_property(lua, id, &name) else {
            continue;
        };
        let Some(pid) = with_world(lua, |w| {
            crate::api::properties::stored_property(w, id, name)
        }) else {
            continue;
        };
        let Some(ty) = with_world(lua, |w| Some(w.dom.database().property(pid).ty)) else {
            continue;
        };
        let Ok(target) = crate::runtime::ctx::convert::from_lua(lua, &value, ty) else {
            continue;
        };
        given.retain(|(property, _)| *property != pid);
        given.push((pid, target.clone()));
        let free = with_world(lua, |w| {
            own || before.contains(&pid)
                || (!w.dom.is_set(id, pid) && !w.area[INTERFACE].styles.is_explicit(id, pid))
        });
        if !free {
            continue;
        }
        let canonical = with_world(lua, |w| w.dom.database().property(pid).name);
        let spec = transition::pick(&transitions, name)
            .or_else(|| transition::pick(&transitions, canonical));
        let Some(spec) = spec else {
            with_world(lua, |w| w.area[INTERFACE].styles.running.remove(&(id, pid)));
            let written = quietly(lua, id, pid, || {
                crate::api::instance::write_property(lua, id, name, &value)
            });
            if let Ok(Ok(())) = written {
                now.insert(pid);
            }
            continue;
        };
        let current = with_world(lua, |w| w.dom.property(id, pid));
        let Some(current) = current else {
            continue;
        };
        let key = (id, pid);
        let existing = with_world(lua, |w| w.area[INTERFACE].styles.running.get(&key).cloned());
        if let Some(running) = existing
            && running.to == target
            && running.spec == spec
        {
            let (sample, finished) = running.sample(now_time);
            if quietly(lua, id, pid, || write_converted(lua, id, name, &sample, ty)) {
                now.insert(pid);
                restate(&mut given, sample);
                if finished {
                    with_world(lua, |w| w.area[INTERFACE].styles.running.remove(&key));
                }
            } else {
                with_world(lua, |w| w.area[INTERFACE].styles.running.remove(&key));
            }
            continue;
        }
        if current == target || !transition::animatable(&current, &target) {
            with_world(lua, |w| w.area[INTERFACE].styles.running.remove(&key));
            if quietly(lua, id, pid, || write_converted(lua, id, name, &target, ty)) {
                now.insert(pid);
            }
            continue;
        }
        let running = transition::Running {
            from: current,
            to: target,
            start: now_time,
            spec,
        };
        let (sample, finished) = running.sample(now_time);
        if quietly(lua, id, pid, || write_converted(lua, id, name, &sample, ty)) {
            now.insert(pid);
            restate(&mut given, sample);
            if finished {
                with_world(lua, |w| w.area[INTERFACE].styles.running.remove(&key));
            } else {
                with_world(lua, |w| {
                    w.area[INTERFACE].styles.running.insert(key, running)
                });
            }
        }
    }
    for pid in before.difference(&now) {
        with_world(lua, |w| {
            w.area[INTERFACE].styles.running.remove(&(id, *pid));
        });
        let _ = quietly(lua, id, *pid, || {
            crate::api::methods::mutate(lua, |w| w.dom.reset_property(id, *pid))
        });
    }
    with_world(lua, |w| {
        w.area[INTERFACE]
            .styles
            .running
            .retain(|&(instance, pid), _| instance != id || now.contains(&pid));
        if !now.is_empty() {
            w.styled.0.insert(id, now);
        }
        let last = w.area[INTERFACE]
            .styles
            .given
            .remove(&id)
            .unwrap_or_default();
        let changed =
            last.len() != given.len() || given.iter().any(|styled| !last.contains(styled));
        if !given.is_empty() {
            w.area[INTERFACE].styles.given.insert(id, given);
        }
        changed
    })
}

fn restate(given: &mut [(PropertyId, Value)], value: Value) {
    if let Some(last) = given.last_mut() {
        last.1 = value;
    }
}
