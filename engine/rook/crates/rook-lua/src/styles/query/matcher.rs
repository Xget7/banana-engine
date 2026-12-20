//! Evaluate parsed selectors against the current hierarchy and caller permissions.

use super::*;
use crate::api::instance::readable_property;
use rook_reflection::{EnumId, PropertyType};
use rook_types::Value;
use rustc_hash::FxHashSet;

pub(super) struct Matcher<'a> {
    pub(super) lua: &'a Lua,
}

impl Matcher<'_> {
    /// Work left to right in DOM pre-order. A descendant step propagates
    /// the matching parents down the tree; a child step uses them once.
    /// No recursion over long chains or backtracking through ancestors.
    pub(crate) fn matching(
        &self,
        scope: InstanceId,
        descendants: &[InstanceId],
        selectors: &[Selector],
    ) -> FxHashSet<InstanceId> {
        let mut result = FxHashSet::default();
        for selector in selectors {
            let mut parents: FxHashSet<_> = [scope].into_iter().collect();
            for (join, compound) in selector.joins.iter().zip(&selector.parts) {
                let mut hits = FxHashSet::default();
                for &id in descendants {
                    let Some(parent) = with_world(self.lua, |w| w.dom.parent(id)) else {
                        continue;
                    };
                    if !parents.contains(&parent) {
                        continue;
                    }
                    if *join == Combinator::Descendant {
                        parents.insert(id);
                    }
                    if self.matches_compound(id, compound) {
                        hits.insert(id);
                    }
                }
                for pseudo in &compound.pseudos {
                    if hits.is_empty() {
                        break;
                    }
                    self.filter_pseudo(scope, descendants, pseudo, &mut hits);
                }
                parents = hits;
                if parents.is_empty() {
                    break;
                }
            }
            result.extend(parents);
        }
        result
    }

    fn matches_compound(&self, id: InstanceId, compound: &Compound) -> bool {
        if let Some(class) = &compound.class
            && !with_world(self.lua, |w| w.dom.is_a(id, class))
        {
            return false;
        }
        if let Some(name) = &compound.name
            && with_world(self.lua, |w| w.dom.name(id) != name)
        {
            return false;
        }
        if !compound.tags.is_empty()
            && !with_world(self.lua, |w| {
                compound.tags.iter().all(|tag| w.dom.has_tag(id, tag))
            })
        {
            return false;
        }
        compound
            .filters
            .iter()
            .all(|filter| self.matches_filter(id, filter))
    }

    fn matches_filter(&self, id: InstanceId, filter: &Filter) -> bool {
        match filter {
            Filter::AttributeExists(name) => {
                with_world(self.lua, |w| w.dom.attribute(id, name).is_some())
            }
            Filter::Attribute { name, op, value } => {
                let found = with_world(self.lua, |w| w.dom.attribute(id, name).cloned());
                found.is_some_and(|v| literal_matches(&v, None, *op, value))
            }
            Filter::Property { name, op, value } => {
                if matches!(name.as_str(), "ClassName" | "className") {
                    if *op != CompareOp::Eq {
                        return false;
                    }
                    let class = with_world(self.lua, |w| w.dom.class_name(id).to_owned());
                    return matches!(value, Literal::String(s) if *s == class);
                }
                let Ok(Some((pid, property))) = readable_property(self.lua, id, name) else {
                    return false;
                };
                let (found, enum_id) = with_world(self.lua, |w| {
                    let db = w.dom.database();
                    let found = w
                        .styles
                        .unstyled(w, id, pid)
                        .or_else(|| crate::api::properties::get(w, id, property))
                        .or_else(|| w.dom.property(id, pid));
                    let enum_id = match db.property(pid).ty {
                        PropertyType::Enum(e) => Some(e),
                        PropertyType::Value(_) => None,
                    };
                    (found, enum_id)
                });
                found.is_some_and(|v| literal_matches(&v, enum_id, *op, value))
            }
        }
    }

    fn filter_pseudo(
        &self,
        scope: InstanceId,
        descendants: &[InstanceId],
        pseudo: &Pseudo,
        hits: &mut FxHashSet<InstanceId>,
    ) {
        match pseudo {
            Pseudo::Not(list) => {
                let excluded = self.matching(scope, descendants, list);
                hits.retain(|id| !excluded.contains(id));
            }
            Pseudo::Has(list) => hits.retain(|&id| {
                let children = with_world(self.lua, |w| w.dom.descendants(id));
                !self.matching(id, &children, list).is_empty()
            }),
            Pseudo::InRadius { radius, selectors } => {
                let anchors = self.matching(scope, descendants, selectors);
                with_world(self.lua, |w| {
                    let positions: Vec<_> = anchors
                        .into_iter()
                        .filter_map(|id| position_of(w, id))
                        .collect();
                    hits.retain(|&id| {
                        let Some(position) = position_of(w, id) else {
                            return false;
                        };
                        positions.iter().any(|other| {
                            let dx = f64::from(position[0]) - f64::from(other[0]);
                            let dy = f64::from(position[1]) - f64::from(other[1]);
                            let dz = f64::from(position[2]) - f64::from(other[2]);
                            dx * dx + dy * dy + dz * dz <= radius * radius
                        })
                    });
                });
            }
        }
    }
}

fn position_of(w: &crate::runtime::world::World, id: InstanceId) -> Option<[f32; 3]> {
    w.dom.get(id)?;
    if w.dom.is_a(id, "BasePart") {
        let c = crate::api::properties::cframe(w, id);
        return Some([c.position.x, c.position.y, c.position.z]);
    }
    if w.dom.is_a(id, "Model") {
        let c = crate::api::methods::physics::models::pivot_of(w, id);
        return Some([c.position.x, c.position.y, c.position.z]);
    }
    None
}

fn literal_matches(
    value: &Value,
    enum_info: Option<EnumId>,
    op: CompareOp,
    literal: &Literal,
) -> bool {
    match literal {
        Literal::Bool(b) => op == CompareOp::Eq && matches!(value, Value::Bool(v) if v == b),
        Literal::Number(n) => {
            let number = value.as_number().or_else(|| value.as_enum().map(f64::from));
            number.is_some_and(|v| compare_op(v, *n, op))
        }
        Literal::String(s) => {
            if op != CompareOp::Eq {
                return false;
            }
            match value {
                Value::String(v) => v == s,
                Value::ContentId(v) => v.as_str() == s,
                Value::Enum(v) => {
                    enum_info.and_then(|e| rook_reflection::database().enum_info(e).item_name(*v))
                        == Some(s.as_str())
                }
                Value::EnumItem { enum_type, value } => {
                    rook_reflection::database()
                        .enum_by_name(enum_type)
                        .and_then(|e| e.item_name(*value))
                        == Some(s.as_str())
                }
                _ => false,
            }
        }
    }
}

fn compare_op(left: f64, right: f64, op: CompareOp) -> bool {
    match op {
        CompareOp::Eq => left == right,
        CompareOp::Gt => left > right,
        CompareOp::Lt => left < right,
        CompareOp::Ge => left >= right,
        CompareOp::Le => left <= right,
    }
}
