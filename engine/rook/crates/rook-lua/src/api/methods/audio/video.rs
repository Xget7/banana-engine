use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::{Args, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("VideoService", "CreateVideoSamplerAsync") => create_sampler,
        ("VideoSampler", "GetSamplesAtTimesAsync") => samples_at_times,
        _ => return None,
    })
}

fn create_sampler(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if matches!(a.get(0), LuaValue::String(_)) {
        let options = a.get(1);
        if !matches!(options, LuaValue::Nil | LuaValue::Table(_)) {
            return Err(cast_error(options, "Dictionary"));
        }
    } else {
        a.check_declared(lua)?;
    }
    let refusal = if with_world(lua, |w| w.is_client) {
        "Unable to create VideoSampler: Failed to construct AssetDelivery v3 batch request entry"
    } else {
        "VideoSampler can only be created on the Client"
    };
    Err(ScriptError(refusal.into()))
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
