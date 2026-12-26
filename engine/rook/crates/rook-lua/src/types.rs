//! `Vector3` is Luau's native `vector` (as on Roblox, where
//! `type(Vector3.new())` is `"vector"`), with a metatable for its members.
//! The rest are userdata. Member lists and constructors follow the
//! creator-docs datatype pages.

pub(crate) mod capabilities;
pub(crate) mod catalog;
pub mod color;
pub mod content;
pub(crate) mod datetime;
mod dock_widget;
pub mod enums;
pub mod float_curve;
pub mod format;
pub mod gui;
pub(crate) mod instance_handle;
pub mod members;
pub mod opaque;
pub mod path;
pub(crate) mod random;
pub mod rotation_curve;
pub mod sequences;
mod shared_table;
pub mod space;
pub(crate) mod tween_info;
pub mod user;
pub mod value_curve;

pub(crate) use capabilities::LCapabilities;
pub use color::{LBrickColor, LColor3};
pub use content::LContent;
pub use format::{fmt_f32, fmt_g};
pub use gui::font::LFont;
pub use gui::udim::{LUDim, LUDim2};
pub(crate) use opaque::{LAxes, LFaces, LOther, LPhysicalProperties};
pub use path::LPathWaypoint;
pub use sequences::{LColorSequence, LNumberRange, LNumberSequence};
pub(crate) use shared_table::LSharedTable;
pub use space::cframe::LCFrame;
pub use space::geometry::{LRay, LRect, LRegion3, LRegion3int16};
pub use space::vector::{LVector2, LVector2int16, LVector3int16};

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

pub fn install(lua: &Lua) -> mlua::Result<()> {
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
