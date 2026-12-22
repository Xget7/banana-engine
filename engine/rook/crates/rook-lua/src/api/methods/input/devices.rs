//! UserInputService's device sensor queries and recentering. Rook runs
//! on desktops with no accelerometer or gyroscope, so the values sit at
//! zero and the head recenter is a no-op (AccelerometerEnabled and
//! GyroscopeEnabled default to false). A server has no sensors to ask.

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::{CFrame, UserInputState, UserInputType};

use crate::api::instance::push_instance;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::space::cframe::LCFrame;

fn sensor(
    lua: &Lua,
    method: &str,
    slot: fn(&mut crate::runtime::world::InputState) -> &mut Option<InstanceId>,
    input_type: UserInputType,
) -> ApiResult<Option<InstanceId>> {
    if !with_world(lua, |w| w.is_client) {
        return Err(ScriptError(format!(
            "{method} data can only be used from local scripts"
        )));
    }
    let existing = with_world(lua, |w| {
        let id = *slot(&mut w.input);
        id.filter(|&id| !w.dom.is_destroyed(id))
    });
    if existing.is_some() {
        return Ok(existing);
    }
    Ok(with_world(lua, |w| {
        let id = crate::input_object(
            &mut w.dom,
            0,
            input_type,
            UserInputState::Change,
            (0.0, 0.0),
            (0.0, 0.0),
        )?;
        *slot(&mut w.input) = Some(id);
        Some(id)
    }))
}

fn int_instance(lua: &Lua, id: Option<InstanceId>) -> ApiResult<Outcome> {
    match id {
        Some(id) => Outcome::ret(lua, push_instance(lua, id)?),
        None => Outcome::ret(lua, mlua::Value::Nil),
    }
}

pub(super) fn get_device_acceleration(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let id = sensor(
        lua,
        "GetDeviceAcceleration",
        |input| &mut input.device_acceleration,
        UserInputType::Accelerometer,
    )?;
    int_instance(lua, id)
}

pub(super) fn get_device_gravity(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let id = sensor(
        lua,
        "GetDeviceGravity",
        |input| &mut input.device_gravity,
        UserInputType::Accelerometer,
    )?;
    int_instance(lua, id)
}

/// The rotation delta InputObject and the device's current rotation
/// CFrame, which is the identity without a gyroscope.
pub(super) fn get_device_rotation(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let id = sensor(
        lua,
        "GetDeviceRotation",
        |input| &mut input.device_rotation,
        UserInputType::Gyro,
    )?;
    let Some(id) = id else {
        return Outcome::ret(lua, (mlua::Value::Nil, LCFrame(CFrame::IDENTITY)));
    };
    Outcome::ret(lua, (push_instance(lua, id)?, LCFrame(CFrame::IDENTITY)))
}

/// No headset is tracked, so recentering leaves every tracked CFrame at
/// its identity.
pub(super) fn recenter_user_head_cframe(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, ())
}
