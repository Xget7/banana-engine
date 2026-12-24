//! `PathWaypoint`: where a computed Path's agent walks, what it does
//! there, and which navigation area made it (creator-docs PathWaypoint).
//! Constructed by `PathfindingService` for `Path:GetWaypoints`, and by a
//! script through `PathWaypoint.new`.

use mlua::{
    Lua, MetaMethod, MultiValue, UserData, UserDataFields, UserDataMethods, UserDataRef,
    Value as LuaValue,
};
use rook_reflection::{EnumId, database};
use rook_types::Vector3;

use crate::runtime::ctx::args::type_name;
use crate::runtime::ctx::convert::{from_lua_vector, lua_vector};
use crate::runtime::ctx::errors::script_line;
use crate::types::enums::push_item;

/// The action's enum (`Enum.PathWaypointAction`).
fn action_enum() -> EnumId {
    static ID: std::sync::LazyLock<EnumId> = std::sync::LazyLock::new(|| {
        database()
            .enum_by_name("PathWaypointAction")
            .expect("PathWaypointAction")
            .id
    });
    *ID
}

/// `PathWaypointAction.Walk` (0), the default action.
fn walk() -> u32 {
    database()
        .enum_info(action_enum())
        .item_value("Walk")
        .unwrap_or(0)
}

fn action_name(value: u32) -> &'static str {
    database()
        .enum_info(action_enum())
        .item_name(value)
        .unwrap_or("Walk")
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LPathWaypoint {
    pub position: Vector3,
    pub action: u32,
    pub label: String,
}

impl UserData for LPathWaypoint {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "PathWaypoint");
        f.add_field_method_get("Position", |_, t| Ok(lua_vector(t.position)));
        f.add_field_method_get("Action", |lua, t| push_item(lua, action_enum(), t.action));
        f.add_field_method_get("Label", |_, t| Ok(t.label.clone()));
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(
            MetaMethod::NewIndex,
            |_, _, (key, _): (mlua::LuaString, LuaValue)| -> mlua::Result<()> {
                let key = key.to_string_lossy();
                Err(crate::types::err(
                    if ["Position", "Action", "Label"].contains(&key.as_str()) {
                        format!(
                            "{key} member of PathWaypoint is read-only and cannot be assigned to"
                        )
                    } else {
                        format!("{key} is not a valid member of PathWaypoint")
                    },
                ))
            },
        );
        crate::types::members::add_unknown(
            m,
            "PathWaypoint",
            crate::types::members::Wording::Plain,
        );
        m.add_meta_method(MetaMethod::Eq, |_, t, o: UserDataRef<LPathWaypoint>| {
            Ok(t.position == o.position && t.action == o.action && t.label == o.label)
        });
        m.add_meta_method(MetaMethod::ToString, |_, t, ()| {
            Ok(format!(
                "{{{}, {}, {}}}, {}, {}",
                crate::types::fmt_f32(t.position.x()),
                crate::types::fmt_f32(t.position.y()),
                crate::types::fmt_f32(t.position.z()),
                action_name(t.action),
                t.label
            ))
        });
    }
}

/// `PathWaypoint.new(position?, action?, label?)`. The position defaults to
/// the origin, the action to Walk and the label to the empty string
/// (creator-docs PathWaypoint).
fn path_waypoint_new(lua: &Lua, args: MultiValue) -> mlua::Result<LPathWaypoint> {
    let args = args.into_vec();
    let position = match args.first() {
        Some(LuaValue::Vector(v)) => from_lua_vector(*v),
        None | Some(LuaValue::Nil) => Vector3::ZERO,
        Some(other) => {
            let place = script_line(lua)
                .map_or_else(String::new, |(source, line)| format!("{source}:{line}: "));
            return Err(crate::types::err(format!(
                "{place}invalid argument #1 to 'new' (Vector3 expected, got {})",
                type_name(other)
            )));
        }
    };
    let action = match args.get(1) {
        Some(v) => {
            crate::types::enums::item_value(lua, v, "PathWaypointAction").unwrap_or_else(walk)
        }
        None => walk(),
    };
    let label = match args.get(2) {
        Some(LuaValue::String(s)) => s.to_string_lossy(),
        Some(LuaValue::Integer(n)) => n.to_string(),
        Some(LuaValue::Number(n)) => crate::runtime::ctx::args::format_number(*n),
        _ => String::new(),
    };
    Ok(LPathWaypoint {
        position,
        action,
        label,
    })
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let table = lua.create_table()?;
    table.set("new", lua.create_function(path_waypoint_new)?)?;
    lua.globals().set("PathWaypoint", table)
}
