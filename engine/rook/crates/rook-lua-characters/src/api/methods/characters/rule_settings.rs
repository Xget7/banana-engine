use glam::Vec3;
use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::{Dom, InstanceId};
use rook_reflection::{Property, PropertyKind, PropertyType, database};
use rook_types::Value;

use crate::runtime::ctx::convert::from_lua_vector;
use crate::types::enums;

const LARGEST_WHOLE_NUMBER: f64 = 9_007_199_254_740_992.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Setting {
    Bool(bool),
    Item(&'static str),
    Vector(Vec3),
    Id(i64),
}

pub(super) trait Category: Default {
    const CLASS: &'static str;

    fn read(&mut self, name: &str, setting: Setting) -> Option<()>;
}

impl Setting {
    fn from_lua(lua: &Lua, ty: PropertyType, value: &LuaValue) -> Option<Self> {
        if let PropertyType::Enum(id) = ty {
            if matches!(value, LuaValue::Number(n) if n.fract() != 0.0) {
                return None;
            }
            let item = enums::coerce(lua, value, id).ok()?;
            return database().enum_info(id).item_name(item).map(Self::Item);
        }
        Some(match value {
            LuaValue::Boolean(b) => Self::Bool(*b),
            LuaValue::Vector(v) => Self::Vector(from_lua_vector(*v).0),
            LuaValue::Integer(n) => Self::Id(crate::runtime::ctx::convert::whole(*n)),
            LuaValue::Number(n) if n.fract() == 0.0 && n.abs() <= LARGEST_WHOLE_NUMBER => {
                Self::Id(*n as i64)
            }
            _ => return None,
        })
    }

    fn from_value(ty: PropertyType, value: &Value) -> Option<Self> {
        Some(match (ty, value) {
            (PropertyType::Enum(id), Value::Enum(n)) => {
                Self::Item(database().enum_info(id).item_name(*n)?)
            }
            (_, Value::Bool(b)) => Self::Bool(*b),
            (_, Value::Vector3(v)) => Self::Vector(v.0),
            (_, Value::Int64(n)) => Self::Id(*n),
            _ => return None,
        })
    }

    pub(super) fn bool(self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(b),
            _ => None,
        }
    }

    pub(super) fn item(self) -> Option<&'static str> {
        match self {
            Self::Item(name) => Some(name),
            _ => None,
        }
    }

    pub(super) fn dimensions(self) -> Option<Vec3> {
        match self {
            Self::Vector(v) if v.is_finite() && v.min_element() > 0.0 => Some(v),
            _ => None,
        }
    }

    pub(super) fn finite(self) -> Option<Vec3> {
        match self {
            Self::Vector(v) if v.is_finite() => Some(v),
            _ => None,
        }
    }

    pub(super) fn percentages(self) -> Option<Vec3> {
        match self {
            Self::Vector(v) if v.is_finite() && v.min_element() >= 0.0 => Some(v),
            _ => None,
        }
    }

    pub(super) fn whole(self) -> Option<i64> {
        match self {
            Self::Id(id) => Some(id),
            _ => None,
        }
    }

    pub(super) fn asset(self) -> Option<i64> {
        match self {
            Self::Id(id) if id >= -1 => Some(id),
            _ => None,
        }
    }
}

fn properties(class: &str) -> impl Iterator<Item = &'static Property> {
    let db = database();
    db.class_by_name(class)
        .into_iter()
        .flat_map(|c| &c.own_properties)
        .map(|&id| db.property(id))
}

pub(super) fn has_property(class: &str, name: &str) -> bool {
    properties(class).any(|p| p.name == name)
}

fn problem<C: Category>(name: &str) -> String {
    format!("Invalid or unsupported {}.{name}", C::CLASS)
}

fn current_name<C: Category>(pinned: &Property) -> &'static str {
    properties(C::CLASS)
        .find(|p| matches!(p.kind, PropertyKind::Alias { canonical } if canonical == pinned.name))
        .map_or(pinned.name, |p| p.name)
}

pub(super) fn key_label(name: &LuaValue) -> String {
    name.as_string().map_or_else(
        || name.type_name().to_owned(),
        mlua::LuaString::to_string_lossy,
    )
}

pub(super) fn from_table<C: Category>(
    lua: &Lua,
    table: &Table,
    errors: &mut Vec<String>,
) -> mlua::Result<C> {
    let mut category = C::default();
    for pair in table.pairs::<LuaValue, LuaValue>() {
        let (name, value) = pair?;
        let name = key_label(&name);
        let read = properties(C::CLASS).find(|p| p.name == name).and_then(|p| {
            let canonical = match p.kind {
                PropertyKind::Alias { canonical } => canonical,
                PropertyKind::Canonical(_) => p.name,
            };
            category.read(canonical, Setting::from_lua(lua, p.ty, &value)?)
        });
        if read.is_none() {
            errors.push(problem::<C>(&name));
        }
    }
    Ok(category)
}

pub(super) fn from_dom<C: Category>(dom: &Dom, id: InstanceId, errors: &mut Vec<String>) -> C {
    let mut category = C::default();
    let Some(class) = database().class_by_name(C::CLASS) else {
        return category;
    };
    for p in properties(C::CLASS) {
        if matches!(p.kind, PropertyKind::Alias { .. }) || !dom.is_set(id, p.id) {
            continue;
        }
        let Some(value) = dom.property(id, p.id) else {
            continue;
        };
        if dom.default_value(class.id, p.id).as_ref() == Some(&value) {
            continue;
        }
        let read = Setting::from_value(p.ty, &value).and_then(|s| category.read(p.name, s));
        if read.is_none() {
            errors.push(problem::<C>(current_name::<C>(p)));
        }
    }
    category
}
