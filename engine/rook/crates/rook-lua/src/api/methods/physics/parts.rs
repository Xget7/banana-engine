//! World geometry and mechanics on BasePart: closest surface points,
//! resizing (including the deprecated lowercase alias) and torque
//! conversions.

use glam::Vec3;
use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::{NormalId, Vector3};

use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::vector3_to_lua;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("BasePart", "GetClosestPointOnSurface") => closest_point_on_surface,
        ("BasePart", "Resize" | "resize") => resize,
        ("BasePart", "AngularAccelerationToTorque") => angular_acceleration_to_torque,
        ("BasePart", "TorqueToAngularAcceleration") => torque_to_angular_acceleration,
        _ => return None,
    })
}

fn opt_vector(a: &Args, i: usize) -> ApiResult<Vec3> {
    match a.get(i) {
        mlua::Value::Nil => Ok(Vec3::ZERO),
        _ => Ok(a.vector3(i)?.0),
    }
}

fn closest_point_on_surface(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let point = a.vector3(0)?.0;
    let found = with_world(lua, |w| {
        if w.dom.class_name(this) == "Terrain" {
            return Err(ScriptError(
                "BasePart:GetClosestPointOnSurface is not supported for Terrain geometry".into(),
            ));
        }
        w.physics
            .closest_point_on_surface(&w.dom, this, point)
            .ok_or_else(|| {
                ScriptError(
                    "BasePart:GetClosestPointOnSurface failed: unsupported collision geometry"
                        .into(),
                )
            })
    })?;
    Outcome::ret(lua, vector3_to_lua(Vector3(found)))
}

fn resize(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let normal_id = a.enum_value(lua, 0, "NormalId")?;
    let normal = NormalId::from_u32(normal_id)
        .ok_or_else(|| ScriptError("Unable to cast double to NormalId".into()))?;
    let delta = a.number(1)?;
    let resized = mutate(lua, |w| {
        w.physics.resize_part(&mut w.dom, this, normal, delta)
    })?;
    Outcome::ret(lua, resized)
}

fn angular_acceleration_to_torque(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let acceleration = a.vector3(0)?.0;
    let velocity = opt_vector(a, 1)?;
    let torque = with_world(lua, |w| {
        w.physics
            .angular_acceleration_to_torque(&mut w.dom, this, acceleration, velocity)
    });
    Outcome::ret(lua, vector3_to_lua(Vector3(torque)))
}

fn torque_to_angular_acceleration(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let torque = a.vector3(0)?.0;
    let velocity = opt_vector(a, 1)?;
    let acceleration = with_world(lua, |w| {
        w.physics
            .torque_to_angular_acceleration(&mut w.dom, this, torque, velocity)
    });
    Outcome::ret(lua, vector3_to_lua(Vector3(acceleration)))
}
