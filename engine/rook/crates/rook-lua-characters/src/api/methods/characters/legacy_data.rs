use mlua::{Lua, Value as LuaValue};

use crate::api::instance::instance_id;
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::{Args, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError};

#[derive(Clone, Copy)]
enum Kind {
    Boolean,
    Number,
    String,
    Instance,
}

pub(super) fn native(name: &str) -> Option<RawMethod> {
    Some(match name {
        "WaitForDataReady" | "waitForDataReady" => |lua, _, _| Outcome::ret(lua, true),
        "SaveBoolean" | "saveBoolean" => |lua, _, a| save(lua, a, Kind::Boolean),
        "SaveNumber" | "saveNumber" => |lua, _, a| save(lua, a, Kind::Number),
        "SaveString" | "saveString" => |lua, _, a| save(lua, a, Kind::String),
        "SaveInstance" | "saveInstance" => |lua, _, a| save(lua, a, Kind::Instance),
        "LoadBoolean" | "loadBoolean" => |lua, _, a| load(lua, a, Kind::Boolean),
        "LoadNumber" | "loadNumber" => |lua, _, a| load(lua, a, Kind::Number),
        "LoadString" | "loadString" => |lua, _, a| load(lua, a, Kind::String),
        "LoadInstance" | "loadInstance" => |lua, _, a| load(lua, a, Kind::Instance),
        _ => return None,
    })
}

fn require_key(a: &Args) -> ApiResult<()> {
    if a.get(0).is_nil() {
        Err(a.missing(0))
    } else {
        Ok(())
    }
}

fn save(lua: &Lua, a: &Args, kind: Kind) -> ApiResult<Outcome> {
    require_key(a)?;
    let value = a.get(1);
    let absent = match kind {
        Kind::Instance => a.len() < 2,
        _ => value.is_nil(),
    };
    if absent {
        return Err(a.missing(1));
    }
    match (kind, value) {
        (Kind::Boolean, LuaValue::Boolean(_) | LuaValue::Integer(_) | LuaValue::Number(_))
        | (Kind::Number, LuaValue::Boolean(_))
        | (Kind::String, _)
        | (Kind::Instance, LuaValue::Nil) => {}
        (Kind::Boolean, v) => return Err(cast_error(v, "bool")),
        (Kind::Number, v) => {
            if number_of(v).is_none() {
                return Err(cast_error(v, "double"));
            }
        }
        (Kind::Instance, LuaValue::UserData(u)) if instance_id(u).is_some() => {}
        (Kind::Instance, _) => return Err(ScriptError("Unable to cast value to Object".into())),
    }
    Outcome::ret(lua, ())
}

fn load(lua: &Lua, a: &Args, kind: Kind) -> ApiResult<Outcome> {
    require_key(a)?;
    match kind {
        Kind::Boolean => Outcome::ret(lua, false),
        Kind::Number => Outcome::ret(lua, 0),
        Kind::String => Outcome::ret(lua, ""),
        Kind::Instance => Outcome::ret(lua, LuaValue::Nil),
    }
}
