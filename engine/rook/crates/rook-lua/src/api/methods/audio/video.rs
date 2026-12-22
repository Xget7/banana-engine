use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::{Args, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError};
use crate::types::enums::item_value;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("VideoService", "CreateVideoSamplerAsync") => create_sampler,
        ("VideoSampler", "GetSamplesAtTimesAsync") => samples_at_times,
        _ => return None,
    })
}

fn create_sampler(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    if let LuaValue::Table(options) = a.get(1) {
        let size = options.raw_get::<LuaValue>("Size")?;
        if !size.is_nil() && item_value(lua, &size, "VideoSampleSize").is_none() {
            return Err(cast_error(&size, "VideoSampleSize"));
        }
    }
    Err(ScriptError(
        "VideoService:CreateVideoSamplerAsync cannot load video in Rook".into(),
    ))
}

fn samples_at_times(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    if let LuaValue::Table(times) = a.get(0) {
        for time in times.clone().sequence_values::<LuaValue>() {
            let time = time?;
            if number_of(&time).is_none() {
                return Err(cast_error(&time, "double"));
            }
        }
    }
    Outcome::ret(lua, lua.create_table()?)
}
