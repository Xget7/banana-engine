//! StyleQuery conditions (creator-docs StyleQuery, snapshot 2026-12-18).
//! Conditions live per StyleQuery instance in Styles, evaluate against the
//! query's parent AbsoluteSize and the client's effective settings, and
//! drive IsActive and `@Name` selectors.

use mlua::{IntoLua, Lua, Value as LuaValue};
use rbx_types::NumberRange;
use rook_dom::{Dom, InstanceId};
use rook_reflection::database;
use rook_types::{Value, Vector2};
use rustc_hash::FxHashMap;

use crate::runtime::world::World;
use crate::types::enums::{self, LEnumItem};
use crate::types::{LNumberRange, LVector2};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Condition {
    AspectRatioRange { min: f32, max: f32 },
    MaxSize(Vector2),
    MinSize(Vector2),
    PreferredInput(u32),
    PreferredTextSize(u32),
    ReducedMotionEnabled(bool),
    ViewportDisplaySize(u32),
}

pub(crate) type StyleConditions = FxHashMap<&'static str, Condition>;

fn enum_item(enum_name: &str, item: &str) -> Option<u32> {
    database().enum_by_name(enum_name)?.item_value(item)
}

fn default_item(enum_name: &str, item: &str) -> u32 {
    enum_item(enum_name, item).unwrap_or(0)
}

fn enum_of(value: &LuaValue, enum_name: &str) -> Option<u32> {
    let LuaValue::UserData(ud) = value else {
        return None;
    };
    let item = ud.borrow::<LEnumItem>().ok()?;
    let expected = database().enum_by_name(enum_name)?;
    (item.enum_id == expected.id).then_some(item.value)
}

/// Parse one named condition. Unknown names and values of another type
/// fail with `None`; callers ignore them silently as creator-docs say.
pub(crate) fn parse(name: &str, value: &LuaValue) -> Option<(&'static str, Condition)> {
    let condition = match name {
        "AspectRatioRange" => {
            let LuaValue::UserData(ud) = value else {
                return None;
            };
            let range = ud.borrow::<LNumberRange>().ok()?.0;
            Condition::AspectRatioRange {
                min: range.min,
                max: range.max,
            }
        }
        "MaxSize" | "MinSize" => {
            let LuaValue::UserData(ud) = value else {
                return None;
            };
            let vector = ud.borrow::<LVector2>().ok()?.0;
            if name == "MaxSize" {
                Condition::MaxSize(vector)
            } else {
                Condition::MinSize(vector)
            }
        }
        "PreferredInput" => Condition::PreferredInput(enum_of(value, "PreferredInput")?),
        "PreferredTextSize" => Condition::PreferredTextSize(enum_of(value, "PreferredTextSize")?),
        "ReducedMotionEnabled" => match value {
            LuaValue::Boolean(b) => Condition::ReducedMotionEnabled(*b),
            _ => return None,
        },
        "ViewportDisplaySize" => Condition::ViewportDisplaySize(enum_of(value, "DisplaySize")?),
        _ => return None,
    };
    let key = match name {
        "AspectRatioRange" => "AspectRatioRange",
        "MaxSize" => "MaxSize",
        "MinSize" => "MinSize",
        "PreferredInput" => "PreferredInput",
        "PreferredTextSize" => "PreferredTextSize",
        "ReducedMotionEnabled" => "ReducedMotionEnabled",
        "ViewportDisplaySize" => "ViewportDisplaySize",
        _ => return None,
    };
    Some((key, condition))
}

pub(crate) fn to_lua(lua: &Lua, condition: &Condition) -> mlua::Result<LuaValue> {
    match condition {
        Condition::AspectRatioRange { min, max } => {
            LNumberRange(NumberRange::new(*min, *max)).into_lua(lua)
        }
        Condition::MaxSize(v) | Condition::MinSize(v) => LVector2(*v).into_lua(lua),
        Condition::PreferredInput(v) => enums::enum_item(lua, "PreferredInput", *v),
        Condition::PreferredTextSize(v) => enums::enum_item(lua, "PreferredTextSize", *v),
        Condition::ReducedMotionEnabled(b) => Ok(LuaValue::Boolean(*b)),
        Condition::ViewportDisplaySize(v) => enums::enum_item(lua, "DisplaySize", *v),
    }
}

fn viewport_size(dom: &Dom) -> Vector2 {
    dom.find_service("Workspace")
        .and_then(|ws| dom.ref_property(ws, "CurrentCamera"))
        .and_then(|camera| dom.vector2_property(camera, "ViewportSize"))
        .unwrap_or(Vector2::new(0.0, 0.0))
}

/// Roblox categorizes the viewport by width; creator-docs' CSS comparisons
/// map 600 pixels and below to Small, 601 to 1200 to Medium and 1201 and
/// above to Large. Inference until measured in Studio.
pub(crate) fn viewport_display_size(dom: &Dom) -> u32 {
    let width = viewport_size(dom).0.x;
    let item = if width <= 600.0 {
        "Small"
    } else if width <= 1200.0 {
        "Medium"
    } else {
        "Large"
    };
    default_item("DisplaySize", item)
}

pub(crate) fn preferred_input(dom: &Dom) -> u32 {
    dom.find_service("UserInputService")
        .and_then(|uis| dom.enum_property(uis, "PreferredInput"))
        .unwrap_or_else(|| default_item("PreferredInput", "KeyboardAndMouse"))
}

pub(crate) fn preferred_text_size(w: &World) -> u32 {
    if let Some(root) = w.user_settings
        && let Some(game) = crate::user_settings::game_settings(&w.dom, root)
        && let Some(value) = w.dom.enum_property(game, "PreferredTextSize")
    {
        return value;
    }
    w.dom
        .find_service("GuiService")
        .and_then(|service| w.dom.enum_property(service, "PreferredTextSize"))
        .unwrap_or_else(|| default_item("PreferredTextSize", "Medium"))
}

pub(crate) fn reduced_motion(w: &World) -> bool {
    if let Some(root) = w.user_settings
        && let Some(game) = crate::user_settings::game_settings(&w.dom, root)
        && let Some(value) = w.dom.bool_property(game, "ReducedMotion")
    {
        return value;
    }
    w.dom
        .find_service("GuiService")
        .and_then(|service| w.dom.bool_property(service, "ReducedMotionEnabled"))
        .unwrap_or(false)
}

/// The value a condition compares against the environment, for derived
/// GuiService properties too.
pub(crate) fn gui_property(w: &World, name: &str) -> Option<Value> {
    match name {
        "ViewportDisplaySize" => Some(Value::Enum(viewport_display_size(&w.dom))),
        "PreferredTextSize" => Some(Value::Enum(preferred_text_size(w))),
        "ReducedMotionEnabled" => Some(Value::Bool(reduced_motion(w))),
        _ => None,
    }
}

fn evaluate(w: &World, host: InstanceId, condition: Condition) -> bool {
    match condition {
        Condition::PreferredInput(value) => preferred_input(&w.dom) == value,
        Condition::PreferredTextSize(value) => preferred_text_size(w) == value,
        Condition::ReducedMotionEnabled(value) => reduced_motion(w) == value,
        Condition::ViewportDisplaySize(value) => viewport_display_size(&w.dom) == value,
        Condition::AspectRatioRange { min, max } => {
            let size = w
                .dom
                .vector2_property(host, "AbsoluteSize")
                .unwrap_or(Vector2::new(0.0, 0.0));
            let ratio = size.0.x / size.0.y;
            ratio >= min && ratio < max
        }
        Condition::MaxSize(max) => {
            let size = w
                .dom
                .vector2_property(host, "AbsoluteSize")
                .unwrap_or(Vector2::new(0.0, 0.0));
            size.0.x < max.0.x && size.0.y < max.0.y
        }
        Condition::MinSize(min) => {
            let size = w
                .dom
                .vector2_property(host, "AbsoluteSize")
                .unwrap_or(Vector2::new(0.0, 0.0));
            size.0.x >= min.0.x && size.0.y >= min.0.y
        }
    }
}

pub(crate) fn query_active(w: &World, query: InstanceId) -> bool {
    if !w.dom.is_a(query, "StyleQuery") || w.dom.get(query).is_none() || w.dom.is_destroyed(query) {
        return false;
    }
    let host = w.dom.parent(query).unwrap_or(query);
    w.styles
        .conditions
        .get(&query)
        .is_none_or(|conditions| conditions.values().all(|&c| evaluate(w, host, c)))
}

/// Whether a built-in `@` query name matches the environment.
pub(crate) fn builtin_active(w: &World, name: &str) -> Option<bool> {
    if let Some(rest) = name.strip_prefix("ReducedMotionEnabled") {
        return match rest {
            "True" => Some(reduced_motion(w)),
            "False" => Some(!reduced_motion(w)),
            _ => None,
        };
    }
    if let Some(rest) = name.strip_prefix("PreferredInput")
        && let Some(item) = enum_item("PreferredInput", rest)
    {
        return Some(preferred_input(&w.dom) == item);
    }
    if let Some(rest) = name.strip_prefix("PreferredTextSize")
        && let Some(item) = enum_item("PreferredTextSize", rest)
    {
        return Some(preferred_text_size(w) == item);
    }
    if let Some(rest) = name.strip_prefix("ViewportDisplaySize")
        && let Some(item) = enum_item("DisplaySize", rest)
    {
        return Some(viewport_display_size(&w.dom) == item);
    }
    None
}
