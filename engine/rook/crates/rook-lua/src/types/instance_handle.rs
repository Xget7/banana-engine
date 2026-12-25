use mlua::{
    AnyUserData, Function, Lua, MetaMethod, MultiValue, UserData, UserDataFields, UserDataMethods,
    UserDataRef, Value as LuaValue,
};
use rook_dom::InstanceId;

use crate::api::instance::{borrowed_id, push_instance};
use crate::runtime::ctx::args::{number_of, type_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, with_world};
use crate::types::{err, located, wrong_argument};

const NAME: &str = "InstanceHandle";
const GET: &str = "rook.instance_handle.get";
const WAIT: &str = "rook.instance_handle.wait";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LInstanceHandle(Option<InstanceId>);

impl UserData for LInstanceHandle {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", NAME);
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(MetaMethod::Index, |lua, _, key: String| {
            match key.as_str() {
                "Get" => lua.named_registry_value::<Function>(GET),
                "Wait" => lua.named_registry_value::<Function>(WAIT),
                _ => Err(err(format!("{key} is not a valid member of {NAME}"))),
            }
        });
        m.add_meta_method(
            MetaMethod::NewIndex,
            |_, _, (key, _): (String, LuaValue)| {
                Err::<(), _>(err(format!("{key} is not a valid member of {NAME}")))
            },
        );
        m.add_meta_method(MetaMethod::Eq, |_, t, o: UserDataRef<Self>| Ok(*t == *o));
        m.add_meta_method(MetaMethod::ToString, |lua, t, ()| {
            Ok(t.0.map_or_else(
                || "nil".to_owned(),
                |id| with_world(lua, |w| w.dom.name(id).to_owned()),
            ))
        });
    }
}

fn target(lua: &Lua, value: Option<&LuaValue>, method: &str) -> mlua::Result<Option<InstanceId>> {
    if let Some(LuaValue::UserData(u)) = value
        && let Ok(handle) = u.borrow::<LInstanceHandle>()
    {
        return Ok(handle.0);
    }
    Err(wrong_argument(lua, method, 1, NAME, value))
}

fn instance(lua: &Lua, id: Option<InstanceId>) -> mlua::Result<LuaValue> {
    match id {
        Some(id) => Ok(LuaValue::UserData(push_instance(lua, id)?)),
        None => Ok(LuaValue::Nil),
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "Luau calls it through mlua, which hands it over"
)]
fn wait(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let id = target(lua, args.front(), "Wait")?;
    match args.get(1) {
        None | Some(LuaValue::Nil) => {}
        Some(value) => {
            let seconds = number_of(value).ok_or_else(|| {
                ScriptError(located(
                    lua,
                    format!(
                        "invalid argument #2 (number expected, got {})",
                        type_name(value)
                    ),
                ))
            })?;
            if seconds <= 0.0 {
                return Err("illegal argument #2 (timeOut must be greater than 0)".into());
            }
        }
    }
    Outcome::ret(lua, instance(lua, id)?)
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "Luau calls it through mlua, which hands it over"
)]
fn new(lua: &Lua, args: MultiValue) -> mlua::Result<AnyUserData> {
    let id = match args.front() {
        None | Some(LuaValue::Nil) => None,
        Some(LuaValue::UserData(u)) => Some(
            borrowed_id(u).map_err(|_| err(format!("{NAME}.new expects an Instance argument")))?,
        ),
        Some(_) => return Err(err(format!("{NAME}.new expects an Instance argument"))),
    };
    handle(lua, id)
}

fn handle(lua: &Lua, id: Option<InstanceId>) -> mlua::Result<AnyUserData> {
    let handle = lua.create_userdata(LInstanceHandle(id))?;
    if let Some(id) = id {
        handle.set_user_value(push_instance(lua, id)?)?;
    }
    Ok(handle)
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    lua.set_named_registry_value(
        GET,
        lua.create_function(|lua, args: MultiValue| {
            let id = target(lua, args.front(), "Get")?;
            instance(lua, id)
        })?,
    )?;
    lua.set_named_registry_value(WAIT, api_fn(lua, wait)?)?;
    let table = lua.create_table()?;
    table.set("new", lua.create_function(new)?)?;
    lua.globals().set(NAME, table)
}
