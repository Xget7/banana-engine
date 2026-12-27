//! Instance:QueryDescendants (creator-docs). Unlike StyleRule selectors,
//! queries match property and attribute filters and `:not`, `:has` and
//! `:in-radius`. Numeric comparisons and enum names are inferred.

mod matcher;
mod parser;
#[cfg(test)]
mod tests;

use crate::runtime::ctx::{ApiResult, ScriptError, with_world};
use mlua::Lua;
use rook_dom::InstanceId;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Combinator {
    Child,
    Descendant,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Literal {
    Bool(bool),
    Number(f64),
    String(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum CompareOp {
    Eq,
    Gt,
    Lt,
    Ge,
    Le,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Filter {
    Property {
        name: String,
        op: CompareOp,
        value: Literal,
    },
    AttributeExists(String),
    Attribute {
        name: String,
        op: CompareOp,
        value: Literal,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Pseudo {
    Not(Vec<Selector>),
    Has(Vec<Selector>),
    InRadius {
        radius: f64,
        selectors: Vec<Selector>,
    },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Compound {
    class: Option<String>,
    name: Option<String>,
    tags: Vec<String>,
    filters: Vec<Filter>,
    pseudos: Vec<Pseudo>,
}

/// `joins[i]` relates `parts[i]` to the one before it; `joins[0]` is the
/// relation from the query root (or `:has` anchor) to `parts[0]`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Selector {
    joins: Vec<Combinator>,
    parts: Vec<Compound>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Query {
    pub(crate) selectors: Vec<Selector>,
}

pub(crate) fn parse_query(text: &str) -> Result<Query, ScriptError> {
    Query::parse(text).map_err(|e| match e {
        SelectorError::Measured(message) => ScriptError(message.into()),
        SelectorError::Other(e) => ScriptError(format!("Invalid selector: {e}")),
    })
}

#[derive(Debug)]
enum SelectorError {
    Measured(&'static str),
    Other(String),
}

impl From<String> for SelectorError {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}

impl From<&str> for SelectorError {
    fn from(message: &str) -> Self {
        Self::Other(message.into())
    }
}

impl Query {
    /// Descendants of `scope` currently matching this selector, in tree
    /// pre-order.
    pub(crate) fn matching_descendants(&self, lua: &Lua, scope: InstanceId) -> Vec<InstanceId> {
        let descendants = with_world(lua, |w| w.dom.descendants(scope));
        let matches = matcher::Matcher { lua }.matching(scope, &descendants, &self.selectors);
        descendants
            .into_iter()
            .filter(|id| matches.contains(id))
            .collect()
    }
}

pub(crate) fn query_descendants(
    lua: &Lua,
    scope: InstanceId,
    text: &str,
) -> ApiResult<Vec<InstanceId>> {
    let query = parse_query(text)?;
    let descendants = with_world(lua, |w| w.dom.descendants(scope));
    let matcher = matcher::Matcher { lua };
    let mut found = Vec::new();
    for selector in &query.selectors {
        let hits = matcher.matching(scope, &descendants, std::slice::from_ref(selector));
        found.extend(descendants.iter().copied().filter(|id| hits.contains(id)));
    }
    Ok(found)
}
