//! `Vector3` is Luau's native `vector` (as on Roblox, where
//! `type(Vector3.new())` is `"vector"`), with a metatable for its members.
//! The rest are userdata. Member lists and constructors follow the
//! creator-docs datatype pages.

pub(crate) mod capabilities;
pub(crate) mod catalog;
pub(crate) mod color;
pub(crate) mod content;
pub(crate) mod datetime;
mod dock_widget;
pub(crate) mod enums;
pub(crate) mod float_curve;
pub(crate) mod format;
pub(crate) mod gui;
pub(crate) mod instance_handle;
pub(crate) mod members;
pub(crate) mod opaque;
pub(crate) mod path;
pub(crate) mod random;
pub(crate) mod rotation_curve;
pub(crate) mod sequences;
mod shared_table;
pub(crate) mod space;
pub(crate) mod tween_info;
pub(crate) mod user;
pub(crate) mod value_curve;

pub(crate) use capabilities::LCapabilities;
pub(crate) use color::{LBrickColor, LColor3};
pub(crate) use content::LContent;
pub(crate) use format::{fmt_f32, fmt_g};
pub(crate) use gui::font::LFont;
pub(crate) use gui::udim::{LUDim, LUDim2};
pub(crate) use opaque::{LAxes, LFaces, LOther, LPhysicalProperties};
pub(crate) use path::LPathWaypoint;
pub(crate) use sequences::{LColorSequence, LNumberRange, LNumberSequence};
pub(crate) use shared_table::LSharedTable;
pub(crate) use space::cframe::LCFrame;
pub(crate) use space::geometry::{LRay, LRect, LRegion3, LRegion3int16};
pub(crate) use space::vector::{LVector2, LVector2int16, LVector3int16};

use mlua::{Lua, Value as LuaValue};

use crate::runtime::ctx::{args::type_name, errors::script_line};

/// An error raised to scripts with Roblox's message.
pub(crate) fn err(msg: impl Into<String>) -> mlua::Error {
    mlua::Error::RuntimeError(msg.into())
}

pub(crate) fn located(lua: &Lua, message: impl std::fmt::Display) -> String {
    match script_line(lua) {
        Some((script, line)) => format!("{script}:{line}: {message}"),
        None => message.to_string(),
    }
}

pub(crate) fn wrong_argument(
    lua: &Lua,
    name: &str,
    at: usize,
    expected: &str,
    got: Option<&LuaValue>,
) -> mlua::Error {
    err(located(
        lua,
        match got {
            Some(got) => format!(
                "invalid argument #{at} to '{name}' ({expected} expected, got {})",
                type_name(got)
            ),
            None => format!("missing argument #{at} to '{name}' ({expected} expected)"),
        },
    ))
}

pub(crate) fn wrong_first(lua: &Lua, expected: &str, got: &LuaValue) -> mlua::Error {
    err(located(
        lua,
        format!(
            "invalid argument #1 to 'new' ({expected} expected, got {})",
            type_name(got)
        ),
    ))
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    space::vector::install(lua)?;
    space::cframe::install(lua)?;
    color::install(lua)?;
    gui::udim::install(lua)?;
    sequences::install(lua)?;
    float_curve::install(lua)?;
    rotation_curve::install(lua)?;
    value_curve::install(lua)?;
    space::geometry::install(lua)?;
    enums::install(lua)?;
    gui::font::install(lua)?;
    content::install(lua)?;
    capabilities::install(lua)?;
    catalog::install(lua)?;
    opaque::install(lua)?;
    tween_info::install(lua)?;
    random::install(lua)?;
    space::query::install(lua)?;
    datetime::install(lua)?;
    path::install(lua)?;
    shared_table::install(lua)?;
    user::install(lua)?;
    dock_widget::install(lua)?;
    instance_handle::install(lua)?;
    Ok(())
}

#[cfg(test)]
mod tests;
