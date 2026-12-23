//! StyleSheets: StyleRules set properties on what their selectors match in
//! the trees StyleLinks attach their sheets to (creator-docs "Styling").
//!
//! Each frame, before GUI lays out, the trees that changed (instances
//! added or retagged, a state changing) are styled again; a change to
//! the rules or sheets styles every linked tree again. A rule's values
//! apply only to properties the instance hasn't set itself, so what a
//! script sets wins; `$Name` values are the sheet's attribute `Name`
//! (tokens), looked for in the sheets it derives from too. Rules of
//! higher `Priority` win, then later rules.

mod cascade;
pub(crate) mod conditions;
mod observers;
pub(crate) mod query;
mod selector;
pub(crate) mod transition;

pub(crate) use cascade::restyle;
pub(crate) use observers::tell_observers;

use rustc_hash::{FxHashMap, FxHashSet};
use std::rc::Rc;
use std::sync::LazyLock;

use mlua::{Lua, RegistryKey, Table, Value as LuaValue};
use rook_dom::{Change, Dom, InstanceId};
use rook_reflection::{ClassId, PropertyId};
use rook_types::Value;

use crate::runtime::ctx::with_world;
use crate::runtime::world::World;
use selector::Chain;

/// The classes whose changes restyle every linked tree, resolved once:
/// styling looks at every journal entry.
fn style_classes() -> &'static [ClassId; 5] {
    static CLASSES: LazyLock<[ClassId; 5]> = LazyLock::new(|| {
        let db = rook_reflection::database();
        [
            "StyleRule",
            "StyleSheet",
            "StyleLink",
            "StyleDerive",
            "StyleQuery",
        ]
        .map(|name| db.class_by_name(name).expect(name).id)
    });
    &CLASSES
}

/// Whether the `@name` query filter matches `host`: a built-in environment
/// query, or a live child StyleQuery of that name that is active.
pub(crate) fn query_matches(
    w: &crate::runtime::world::World,
    host: InstanceId,
    name: &str,
) -> bool {
    if let Some(active) = conditions::builtin_active(w, name) {
        return active;
    }
    w.dom.children(host).iter().copied().any(|child| {
        w.dom.class_name(child) == "StyleQuery"
            && !w.dom.is_destroyed(child)
            && w.dom.name(child) == name
            && conditions::query_active(w, child)
    })
}

pub(crate) fn restyle_now(lua: &Lua) -> mlua::Result<()> {
    let start = with_world(lua, |w| w.dom.journal().end());
    restyle(lua)?;
    crate::runtime::threads::dispatch(lua, start);
    Ok(())
}

pub(crate) fn reset_now(lua: &Lua, id: InstanceId, property: PropertyId) -> mlua::Result<()> {
    let start = with_world(lua, |w| {
        if w.styles.is_modified(&w.dom, id, property) {
            w.styles.loud = Some((id, property));
        }
        w.styles.reset_property(id, property);
        w.dom.journal().end()
    });
    let styled = restyle(lua);
    let unrecorded = with_world(lua, |w| {
        w.styles.loud.take().is_some()
            && w.styles.given_value(id, property).is_some()
            && !w.dom.journal().since(start).iter().any(|change| {
                matches!(change, Change::Property { id: i, property: p } if (*i, *p) == (id, property))
            })
    });
    crate::runtime::threads::dispatch(lua, start);
    if unrecorded {
        crate::runtime::threads::fire_change(lua, id, property);
    }
    styled
}

pub(crate) fn settle_queries(w: &mut World) {
    let turned: Vec<(InstanceId, bool)> = (w.styles.queries.iter().copied())
        .filter(|&query| w.dom.parent(query).is_some() && !w.dom.is_destroyed(query))
        .map(|query| (query, conditions::query_active(w, query)))
        .filter(|&(query, active)| {
            w.dom.bool_property(query, "IsActive").unwrap_or(false) != active
        })
        .collect();
    for (query, active) in turned {
        let _ = (w.dom).set_property_by_name(query, "IsActive", Value::Bool(active));
    }
}

#[derive(Debug, Default)]
pub(crate) struct Styles {
    cursor: u64,
    /// Each rule's properties (`SetProperties`), a Lua table.
    pub(crate) properties: FxHashMap<InstanceId, RegistryKey>,
    /// Parsed selectors, by rule, with the text they came from.
    parsed: FxHashMap<InstanceId, (String, Rc<Vec<Chain>>)>,
    /// StyleLinks seen, checked when used.
    links: FxHashSet<InstanceId>,
    /// Whether the DataModel has been searched for StyleLinks yet.
    scanned: bool,
    /// Every linked tree styles again.
    all: bool,
    /// Subtrees to style again.
    pending: FxHashSet<InstanceId>,
    /// Properties styles set on each instance.
    styled: FxHashMap<InstanceId, FxHashSet<PropertyId>>,
    /// Properties a script explicitly set, which styling leaves alone.
    explicit: FxHashMap<InstanceId, FxHashSet<PropertyId>>,
    /// Pseudo-instances made, by what they're under and their class.
    pseudo: FxHashMap<(InstanceId, String), InstanceId>,
    /// StyleQuery conditions, by query instance.
    pub(crate) conditions: FxHashMap<InstanceId, conditions::StyleConditions>,
    pub(crate) given_conditions: FxHashMap<InstanceId, RegistryKey>,
    /// Each rule's transitions (`SetPropertyTransition`), a Lua table.
    pub(crate) transitions: FxHashMap<InstanceId, RegistryKey>,
    /// Interpolations in progress, by styled instance and property.
    pub(crate) running: FxHashMap<(InstanceId, PropertyId), transition::Running>,
    given: FxHashMap<InstanceId, Vec<(PropertyId, Value)>>,
    watched: FxHashMap<(InstanceId, PropertyId), Option<Value>>,
    reached: FxHashSet<InstanceId>,
    restyled: FxHashSet<InstanceId>,
    moved: FxHashSet<InstanceId>,
    quiet: FxHashSet<u64>,
    loud: Option<(InstanceId, PropertyId)>,
    unlisted: FxHashSet<InstanceId>,
    queries: FxHashSet<InstanceId>,
}

impl Styles {
    /// A script set property `property` on `id`: the property is its own
    /// from now on, so a rule that stops matching leaves it be rather than
    /// resetting it (the player list sets its own colors when hovered and
    /// left). Whether a style had set it.
    pub(crate) fn script_wrote(&mut self, id: InstanceId, property: PropertyId) -> bool {
        let styled = (self.styled.get_mut(&id)).is_some_and(|names| names.remove(&property));
        self.running.remove(&(id, property));
        self.explicit.entry(id).or_default().insert(property);
        styled
    }

    fn given_value(&self, id: InstanceId, property: PropertyId) -> Option<&Value> {
        let given = self.given.get(&id)?;
        (given.iter()).find_map(|(name, value)| (*name == property).then_some(value))
    }

    pub(crate) fn is_quiet(&self, position: u64) -> bool {
        self.quiet.contains(&position)
    }

    pub(crate) fn forget_quiet(&mut self, before: u64) {
        if !self.quiet.is_empty() {
            self.quiet.retain(|&position| position >= before);
        }
    }

    pub(crate) fn rule_list(&self, dom: &Dom, base: InstanceId) -> Vec<InstanceId> {
        let rule = style_classes()[0];
        let mut rules: Vec<InstanceId> = (dom.children(base).iter().copied())
            .filter(|&child| dom.is_a_class(child, rule) && !self.unlisted.contains(&child))
            .collect();
        rules.sort_by_key(|&child| dom.number_property(child, "Priority").unwrap_or(0.0) as i64);
        rules
    }

    pub(crate) fn unlist(&mut self, rule: InstanceId) {
        self.unlisted.insert(rule);
    }

    pub(crate) fn is_unlisted(&self, rule: InstanceId) -> bool {
        self.unlisted.contains(&rule)
    }

    pub(crate) fn edited_rule_lists(&mut self, dom: &Dom, from: u64, to: u64) -> Vec<InstanceId> {
        let rule = style_classes()[0];
        let mut bases: Vec<InstanceId> = Vec::new();
        for change in (from..to).filter_map(|position| dom.journal().get(position)) {
            let edited = match change {
                Change::Reparented {
                    id,
                    old_parent,
                    new_parent,
                    ..
                } if dom.is_a_class(*id, rule) => {
                    self.unlisted.remove(id);
                    [*old_parent, *new_parent]
                }
                Change::Property { id, property }
                    if dom.is_a_class(*id, rule)
                        && dom.database().property(*property).name == "Priority"
                        && !self.unlisted.contains(id) =>
                {
                    [dom.parent(*id), None]
                }
                _ => continue,
            };
            for base in edited.into_iter().flatten() {
                if dom.is_a(base, "StyleBase") && !bases.contains(&base) {
                    bases.push(base);
                }
            }
        }
        bases
    }

    /// `ResetPropertyToDefault`: the property is explicit no more, so
    /// apply the matching rule directly over the old value. Marking it
    /// as formerly styled also resets it if no rule matches. This avoids
    /// an observable intermediate write of the default.
    pub(crate) fn reset_property(&mut self, id: InstanceId, property: PropertyId) {
        self.clear_explicit(id, property);
        self.running.remove(&(id, property));
        self.styled.entry(id).or_default().insert(property);
        self.pending.insert(id);
    }

    pub(crate) fn clear_explicit(&mut self, id: InstanceId, property: PropertyId) {
        if let Some(names) = self.explicit.get_mut(&id) {
            names.remove(&property);
        }
    }

    /// The DOM serves layout and rendering with the effective value.
    /// Ordinary Luau reads of an unmodified styled property see the
    /// code-instantiated default (creator-docs Instance:GetStyled).
    pub(crate) fn unstyled(
        &self,
        w: &crate::runtime::world::World,
        id: InstanceId,
        property: PropertyId,
    ) -> Option<rook_types::Value> {
        let fields = self.styled.get(&id)?;
        let dom = &w.dom;
        if !fields.contains(&property) {
            let key = dom.database().property(property).name;
            let stored = crate::api::properties::stored_property(w, id, key)?;
            if !fields.contains(&stored) {
                return None;
            }
        }
        dom.default_value(dom.get(id)?.class, property)
    }

    /// Whether styling currently sets `property` on `id`.
    pub(crate) fn is_styled(&self, id: InstanceId, property: PropertyId) -> bool {
        self.styled
            .get(&id)
            .is_some_and(|names| names.contains(&property))
    }

    /// Whether a script explicitly set `property` on `id`.
    pub(crate) fn is_explicit(&self, id: InstanceId, property: PropertyId) -> bool {
        self.explicit
            .get(&id)
            .is_some_and(|names| names.contains(&property))
    }

    /// Whether `property` was explicitly written or loaded onto `id`,
    /// unlike a value only styling set.
    pub(crate) fn is_modified(&self, dom: &Dom, id: InstanceId, property: PropertyId) -> bool {
        (property == dom.parent_property() && dom.parent(id).is_some())
            || (property == dom.name_property() && dom.name(id) != dom.class_name(id))
            || self.is_explicit(id, property)
            || (dom.is_set(id, property) && !self.is_styled(id, property))
    }

    /// The pseudo-instance of class `class` a rule made under `owner`.
    pub(crate) fn pseudo_of(&self, owner: InstanceId, class: &str) -> Option<InstanceId> {
        self.pseudo.get(&(owner, class.to_owned())).copied()
    }

    /// Drop what styling keeps about `id`, which is being freed.
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.properties.remove(&id);
        self.parsed.remove(&id);
        self.links.remove(&id);
        self.pending.remove(&id);
        self.styled.remove(&id);
        self.explicit.remove(&id);
        self.pseudo
            .retain(|(under, _), made| *under != id && *made != id);
        self.conditions.remove(&id);
        self.given_conditions.remove(&id);
        self.transitions.remove(&id);
        self.running.retain(|&(instance, _), _| instance != id);
        self.given.remove(&id);
        self.watched.retain(|&(instance, _), _| instance != id);
        self.reached.remove(&id);
        self.restyled.remove(&id);
        self.moved.remove(&id);
        self.unlisted.remove(&id);
        self.queries.remove(&id);
    }

    /// Rules changed: style every linked tree again.
    pub(crate) fn invalidate(&mut self) {
        self.all = true;
    }

    /// Note what the journal says must be styled again: called before each
    /// restyle, and before the journal is trimmed at the end of a frame
    /// (scripts change most things after the restyle).
    pub(crate) fn note_changes(&mut self, dom: &Dom) {
        let is_style = |id: InstanceId| style_classes().iter().any(|&c| dom.is_a_class(id, c));
        let changes = dom.journal().since(self.cursor);
        rook_types::count!(JournalReadStyles, changes.len());
        for change in changes {
            match change {
                Change::Created(id) if dom.class_name(*id) == "StyleQuery" => {
                    self.queries.insert(*id);
                }
                Change::Reparented { id, subtree, .. } => {
                    self.moved.insert(*id);
                    for &d in subtree {
                        if dom.class_name(d) == "StyleLink" {
                            self.links.insert(d);
                        }
                    }
                    if subtree.iter().any(|&d| is_style(d)) {
                        self.all = true;
                    } else {
                        self.pending.insert(*id);
                    }
                }
                Change::Property { property, .. }
                    if dom.database().property(*property).name == "IsActive" => {}
                Change::Property { id, .. } | Change::Attribute { id, .. } if is_style(*id) => {
                    self.all = true;
                }
                Change::Property { id, property } => {
                    let name = dom.database().property(*property).name;
                    if matches!(name, "GuiState" | "Name" | "AbsoluteSize") {
                        self.pending.insert(*id);
                    } else if matches!(
                        name,
                        "ViewportSize"
                            | "PreferredInput"
                            | "PreferredTextSize"
                            | "ReducedMotion"
                            | "ViewportDisplaySize"
                            | "ReducedMotionEnabled"
                    ) {
                        self.all = true;
                    }
                }
                Change::TagAdded { id, .. } | Change::TagRemoved { id, .. } => {
                    self.pending.insert(*id);
                }
                _ => {}
            }
        }
        self.cursor = dom.journal().end();
    }
}
