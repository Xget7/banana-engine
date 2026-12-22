use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;

use crate::api::instance::key_of;
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};

const PARAMETERS: &str = "rook.animation_player.parameters";

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("AnimationPlayer", "GetParameter") => get_parameter,
        ("AnimationPlayer", "SetParameter") => set_parameter,
        _ => return None,
    })
}

pub(crate) fn forget(lua: &Lua, id: InstanceId) -> mlua::Result<()> {
    match lua.named_registry_value::<Option<Table>>(PARAMETERS)? {
        Some(all) => all.raw_set(key_of(id), LuaValue::Nil),
        None => Ok(()),
    }
}

fn overrides(lua: &Lua, id: InstanceId) -> mlua::Result<Option<Table>> {
    match lua.named_registry_value::<Option<Table>>(PARAMETERS)? {
        Some(all) => all.raw_get(key_of(id)),
        None => Ok(None),
    }
}

fn get_parameter(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let value = match overrides(lua, this)? {
        Some(own) => own.raw_get::<LuaValue>(name)?,
        None => LuaValue::Nil,
    };
    Outcome::ret(lua, value)
}

fn set_parameter(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let own = match overrides(lua, this)? {
        Some(own) => own,
        None => {
            let all = match lua.named_registry_value::<Option<Table>>(PARAMETERS)? {
                Some(all) => all,
                None => {
                    let all = lua.create_table()?;
                    lua.set_named_registry_value(PARAMETERS, all.clone())?;
                    all
                }
            };
            let own = lua.create_table()?;
            all.raw_set(key_of(this), own.clone())?;
            own
        }
    };
    own.raw_set(name, a.get(1).clone())?;
    Outcome::ret(lua, ())
}
