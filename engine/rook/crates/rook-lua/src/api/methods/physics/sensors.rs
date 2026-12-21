//! SensorBase:Sense and FluidForceSensor output updates (BE-249) and
//! FluidForceSensor:EvaluateAsync (BE-181).
//!
//! FluidForceSensor outputs Force, Torque and CenterOfPressure in the DOM.
//! With UpdateType OnRead (default) output reads recompute them from the
//! parent BasePart's current pose and assembly velocities; Manual keeps
//! the stored outputs until Sense. The aerodynamic
//! model is `rook_physics::fluid`.

use glam::Vec3;
use mlua::{Lua, Value as LuaValue};
use rook_dom::{DomError, InstanceId};
use rook_types::{CFrame, Value, Vector3};

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::{Args, borrow_clone};
use crate::runtime::ctx::convert::{from_lua_vector, vector3_to_lua};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::{dispatch, fire};
use crate::types::LCFrame;

const OUTPUTS: [&str; 3] = ["Force", "Torque", "CenterOfPressure"];

fn is_output(name: &str) -> bool {
    OUTPUTS.contains(&name)
}

fn outputs(w: &crate::runtime::world::World, id: InstanceId) -> (Vec3, Vec3, Vec3) {
    (
        w.dom.vector3_property(id, "Force").unwrap_or(Vec3::ZERO),
        w.dom.vector3_property(id, "Torque").unwrap_or(Vec3::ZERO),
        w.dom
            .vector3_property(id, "CenterOfPressure")
            .unwrap_or(Vec3::ZERO),
    )
}

fn computed(w: &crate::runtime::world::World, id: InstanceId) -> (Vec3, Vec3, Vec3) {
    rook_physics::fluid::evaluate_parent(&w.dom, id)
        .map_or((Vec3::ZERO, Vec3::ZERO, Vec3::ZERO), |f| {
            (f.force, f.torque, f.center_of_pressure)
        })
}

fn store(
    w: &mut crate::runtime::world::World,
    id: InstanceId,
    values: (Vec3, Vec3, Vec3),
) -> Result<(), DomError> {
    w.dom
        .set_property_by_name(id, "Force", Value::Vector3(Vector3(values.0)))?;
    w.dom
        .set_property_by_name(id, "Torque", Value::Vector3(Vector3(values.1)))?;
    w.dom
        .set_property_by_name(id, "CenterOfPressure", Value::Vector3(Vector3(values.2)))
}

/// Recompute the sensor's outputs from its parent part and fire the output
/// event if any value changed.
fn recompute(lua: &Lua, id: InstanceId) -> ApiResult<bool> {
    let (before, after) = with_world(lua, |w| (outputs(w, id), computed(w, id)));
    if before == after {
        return Ok(false);
    }
    let start = with_world(lua, |w| w.dom.journal().end());
    with_world(lua, |w| store(w, id, after)).map_err(ScriptError::from)?;
    dispatch(lua, start);
    fire(lua, &SignalKey::event(id, "OnSensorOutputChanged"), &[]);
    Ok(true)
}

/// Even Manual reads must use the derived-property path. A cached plain
/// read would bypass recomputation after switching modes or on another
/// sensor of the same class.
pub(crate) fn on_read(lua: &Lua, id: InstanceId, name: &str) -> ApiResult<Option<Value>> {
    if !is_output(name) || !with_world(lua, |w| w.dom.is_a(id, "FluidForceSensor")) {
        return Ok(None);
    }
    if with_world(lua, |w| {
        w.dom.enum_item_property(id, "UpdateType") != Some("Manual")
    }) {
        recompute(lua, id)?;
    }
    let stored = with_world(lua, |w| {
        w.dom.vector3_property(id, name).unwrap_or(Vec3::ZERO)
    });
    Ok(Some(Value::Vector3(Vector3(stored))))
}

/// Fire the output-changed event after a script writes a FluidForceSensor
/// output property to a different value.
pub(crate) fn on_write(lua: &Lua, id: InstanceId, name: &str, before: Option<Vec3>) {
    let relevant = with_world(lua, |w| {
        w.dom.is_a(id, "FluidForceSensor") && is_output(name)
    });
    if relevant {
        let after = with_world(lua, |w| w.dom.vector3_property(id, name));
        if after != before {
            fire(lua, &SignalKey::event(id, "OnSensorOutputChanged"), &[]);
        }
    }
}

fn sense(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if with_world(lua, |w| w.dom.is_a(this, "FluidForceSensor")) {
        recompute(lua, this)?;
    }
    Outcome::ret(lua, ())
}

fn vector3_argument(a: &Args, i: usize) -> ApiResult<Vec3> {
    match a.get(i) {
        LuaValue::Vector(v) => Ok(from_lua_vector(*v).0),
        _ => Err(a.cast_error(i, "Vector3")),
    }
}

fn cframe_argument(a: &Args, i: usize) -> ApiResult<CFrame> {
    match a.get(i) {
        LuaValue::UserData(ud) => borrow_clone::<LCFrame>(ud)
            .map(|frame| frame.0)
            .ok_or_else(|| a.cast_error(i, "CoordinateFrame")),
        _ => Err(a.cast_error(i, "CoordinateFrame")),
    }
}

fn evaluate_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let linear = vector3_argument(a, 0)?;
    let angular = vector3_argument(a, 1)?;
    let cframe = cframe_argument(a, 2)?;
    let result = with_world(lua, |w| {
        w.dom
            .parent(this)
            .filter(|&p| w.dom.is_a(p, "BasePart"))
            .map_or(rook_physics::fluid::FluidForce::default(), |part| {
                rook_physics::fluid::evaluate_part(&w.dom, part, linear, angular, cframe)
            })
    });
    Outcome::ret(
        lua,
        (
            vector3_to_lua(Vector3(result.force)),
            vector3_to_lua(Vector3(result.torque)),
            vector3_to_lua(Vector3(result.center_of_pressure)),
        ),
    )
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("SensorBase", "Sense") => sense,
        ("FluidForceSensor", "EvaluateAsync") => evaluate_async,
        _ => return None,
    })
}
