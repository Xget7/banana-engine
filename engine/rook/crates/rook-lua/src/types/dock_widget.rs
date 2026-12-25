use mlua::{
    Lua, MetaMethod, MultiValue, UserData, UserDataFields, UserDataMethods, UserDataRef,
    Value as LuaValue,
};

use crate::runtime::ctx::args::number_of;
use crate::types::enums::{LEnumItem, item_name};
use crate::types::err;
use crate::types::members::{Wording, add_unknown};

const NAME: &str = "DockWidgetPluginGuiInfo";

#[derive(Debug, Clone, PartialEq)]
struct LDockWidgetInfo {
    state: &'static str,
    enabled: bool,
    overrides: bool,
    sizes: [i32; 4],
}

impl UserData for LDockWidgetInfo {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", NAME);
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        add_unknown(m, NAME, Wording::Quoted);
        m.add_meta_method(
            MetaMethod::NewIndex,
            |_, _, (key, _): (String, LuaValue)| {
                Err::<(), _>(err(format!("{key} is not a valid member of {NAME}")))
            },
        );
        m.add_meta_method(MetaMethod::Eq, |_, t, o: UserDataRef<Self>| Ok(*t == *o));
        m.add_meta_method(MetaMethod::ToString, |_, t, ()| {
            let [width, height, least_width, least_height] = t.sizes;
            Ok(format!(
                "InitialDockState:{} InitialEnabled:{} InitialEnabledShouldOverrideRestore:{} FloatingXSize:{width} FloatingYSize:{height} MinWidth:{least_width} MinHeight:{least_height}",
                t.state,
                u8::from(t.enabled),
                u8::from(t.overrides),
            ))
        });
    }
}

fn refused(what: &str) -> mlua::Error {
    err(format!("{NAME}.new {what}"))
}

fn state(lua: &Lua, value: &LuaValue) -> mlua::Result<&'static str> {
    if let LuaValue::UserData(u) = value
        && let Ok(item) = u.borrow::<LEnumItem>()
        && item.enum_name() == "InitialDockState"
    {
        return Ok(item.name());
    }
    if let Some(number) = number_of(value)
        && !matches!(value, LuaValue::String(_))
        && let Some(name) = item_name(lua, value, "InitialDockState")
        && number >= 0.0
    {
        return Ok(name);
    }
    Err(refused("first argument expects InitialDockState input"))
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "Luau calls it through mlua, which hands it over"
)]
fn new(lua: &Lua, args: MultiValue) -> mlua::Result<LDockWidgetInfo> {
    let mut info = LDockWidgetInfo {
        state: "Right",
        enabled: false,
        overrides: false,
        sizes: [0; 4],
    };
    if let Some(value) = args.front() {
        info.state = state(lua, value)?;
    }
    for (at, into, place, name) in [
        (1, &mut info.enabled, "second", "InitialEnabled"),
        (
            2,
            &mut info.overrides,
            "third",
            "InitialEnabledShouldOverrideRestore",
        ),
    ] {
        match args.get(at) {
            None => {}
            Some(LuaValue::Boolean(on)) => *into = *on,
            Some(_) => {
                return Err(refused(&format!(
                    "{place} arg should be a boolean for {name}."
                )));
            }
        }
    }
    let sizes = [
        ("fourth", "FloatingXSize"),
        ("fifth", "FloatingYSize"),
        ("sixth", "MinWidth"),
        ("seventh", "MinHeight"),
    ];
    for (i, (place, name)) in sizes.into_iter().enumerate() {
        match args.get(3 + i) {
            None => {}
            Some(value @ (LuaValue::Integer(_) | LuaValue::Number(_))) => {
                info.sizes[i] = number_of(value).unwrap_or(0.0) as i32;
            }
            Some(_) => {
                return Err(refused(&format!(
                    "{place} argument expects an int for {name}."
                )));
            }
        }
    }
    Ok(info)
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let table = lua.create_table()?;
    table.set("new", lua.create_function(new)?)?;
    lua.globals().set(NAME, table)
}
