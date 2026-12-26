use mlua::{
    AnyUserData, Function, Lua, MetaMethod, MultiValue, Table, UserData, UserDataFields,
    UserDataMethods, UserDataRef, Value as LuaValue,
};
use rook_dom::InstanceId;
use rook_types::Value;

use crate::api::instance::{borrowed_id, push_instance};
use crate::runtime::ctx::args::{number_of, type_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, with_world};
use crate::types::{err, located, wrong_argument};

const NAME: &str = "InstanceHandle";
const GET: &str = "rook.instance_handle.get";
const WAIT: &str = "rook.instance_handle.wait";
const POLL: &str = "rook.instance_handle.poll";

#[derive(Debug, Clone)]
struct LInstanceHandle(Value);

fn resolve(lua: &Lua, value: &Value) -> Option<InstanceId> {
    with_world(lua, |w| w.dom.attribute_target(value))
}

pub(crate) fn value_of(handle: &AnyUserData) -> Option<Value> {
    Some(handle.borrow::<LInstanceHandle>().ok()?.0.clone())
}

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
        m.add_meta_method(MetaMethod::Eq, |lua, t, o: UserDataRef<Self>| {
            Ok(match (resolve(lua, &t.0), resolve(lua, &o.0)) {
                (Some(a), Some(b)) => a == b,
                _ => t.0 == o.0,
            })
        });
        m.add_meta_method(MetaMethod::ToString, |lua, t, ()| {
            Ok(resolve(lua, &t.0).map_or_else(
                || "nil".to_owned(),
                |id| with_world(lua, |w| w.dom.name(id).to_owned()),
            ))
        });
    }
}

fn argument(
    lua: &Lua,
    value: Option<&LuaValue>,
    method: &str,
) -> mlua::Result<(AnyUserData, Value)> {
    if let Some(LuaValue::UserData(u)) = value
        && let Some(target) = value_of(u)
    {
        return Ok((u.clone(), target));
    }
    Err(wrong_argument(lua, method, 1, NAME, value))
}

fn target(lua: &Lua, handle: &AnyUserData, value: &Value) -> mlua::Result<Option<InstanceId>> {
    let id = resolve(lua, value);
    if let Some(id) = id {
        handle.set_user_value(push_instance(lua, id)?)?;
    }
    Ok(id)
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
    let (handle, value) = argument(lua, args.front(), "Wait")?;
    let mut timeout = None;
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
            timeout = Some(seconds);
        }
    }
    let id = target(lua, &handle, &value)?;
    if id.is_none() && matches!(value, Value::RemoteRef(_)) {
        return Ok(Outcome::Call(
            poll(lua)?,
            MultiValue::from_vec(vec![
                LuaValue::UserData(handle),
                timeout.map_or(LuaValue::Nil, LuaValue::Number),
            ]),
        ));
    }
    Outcome::ret(lua, instance(lua, id)?)
}

fn poll(lua: &Lua) -> mlua::Result<Function> {
    if let Some(poll) = lua.named_registry_value::<Option<Function>>(POLL)? {
        return Ok(poll);
    }
    let std: Table = lua.named_registry_value("rook.std")?;
    let poll: Function = lua
        .load(include_str!("../api/luau/instance_handle_wait.luau"))
        .set_name("=InstanceHandle.Wait")
        .call(std)?;
    lua.set_named_registry_value(POLL, poll.clone())?;
    Ok(poll)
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
    handle(lua, Value::Ref(id.map(InstanceId::to_ref)))
}

pub(crate) fn handle(lua: &Lua, value: Value) -> mlua::Result<AnyUserData> {
    let id = resolve(lua, &value);
    let handle = lua.create_userdata(LInstanceHandle(value))?;
    if let Some(id) = id {
        handle.set_user_value(push_instance(lua, id)?)?;
    }
    Ok(handle)
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    lua.set_named_registry_value(
        GET,
        lua.create_function(|lua, args: MultiValue| {
            let (handle, value) = argument(lua, args.front(), "Get")?;
            let id = target(lua, &handle, &value)?;
            instance(lua, id)
        })?,
    )?;
    lua.set_named_registry_value(WAIT, api_fn(lua, wait)?)?;
    let table = lua.create_table()?;
    table.set("new", lua.create_function(new)?)?;
    lua.globals().set(NAME, table)
}
