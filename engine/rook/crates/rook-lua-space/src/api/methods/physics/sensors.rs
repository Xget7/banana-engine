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
use crate::runtime::world::World;
use crate::space_area::{SPACE, SensorSample};
use crate::types::LCFrame;

const AIR: u32 = 1792;
const FLUID_OUTPUTS: [&str; 3] = ["Force", "Torque", "CenterOfPressure"];
const PART_OUTPUTS: [&str; 4] = ["SensedPart", "HitFrame", "HitNormal", "SensedMaterial"];

fn outputs_of(w: &World, id: InstanceId) -> &'static [&'static str] {
    match w.dom.class_name(id) {
        "FluidForceSensor" => &FLUID_OUTPUTS,
        "ControllerPartSensor" => &PART_OUTPUTS,
        _ => &[],
    }
}

fn is_output(w: &World, id: InstanceId, name: &str) -> bool {
    (FLUID_OUTPUTS.contains(&name) || PART_OUTPUTS.contains(&name))
        && outputs_of(w, id).contains(&name)
}

fn stored(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    w.dom.property(id, w.dom.property_id(id, name)?)
}

fn computed(w: &mut World, id: InstanceId) -> Vec<Value> {
    if w.dom.class_name(id) == "ControllerPartSensor" {
        let sensed = w.physics.sense_part(&mut w.dom, id);
        let attached = w.dom.parent(id).is_some_and(|p| w.dom.is_a(p, "BasePart"));
        let kept = match stored(w, id, "HitNormal") {
            Some(Value::Vector3(Vector3(normal))) if attached && normal != Vec3::ZERO => normal,
            _ => Vec3::Y,
        };
        return vec![
            Value::Ref(sensed.map(|s| s.part.to_ref())),
            Value::CFrame(CFrame::from_position(
                sensed.map_or(Vec3::ZERO, |s| s.position),
            )),
            Value::Vector3(Vector3(sensed.map_or(kept, |s| s.normal))),
            Value::Enum(sensed.map_or(AIR, |s| s.material)),
        ];
    }
    let Some(fluid) = rook_physics::fluid::evaluate_parent(&w.dom, id) else {
        return FLUID_OUTPUTS
            .iter()
            .filter_map(|name| stored(w, id, name))
            .collect();
    };
    [fluid.force, fluid.torque, fluid.center_of_pressure]
        .map(|v| Value::Vector3(Vector3(v)))
        .to_vec()
}

fn parent_pose(w: &World, id: InstanceId) -> Option<CFrame> {
    w.dom.cframe_property(w.dom.parent(id)?, "CFrame")
}

fn search(w: &World, id: InstanceId) -> [Option<Value>; 2] {
    ["SearchDistance", "SensorMode"].map(|name| stored(w, id, name))
}

fn sample(w: &World, id: InstanceId) -> SensorSample {
    SensorSample {
        frame: w.scheduler.frame(),
        pose: parent_pose(w, id),
        search: search(w, id),
    }
}

fn due(w: &World, id: InstanceId) -> bool {
    if w.dom.enum_item_property(id, "UpdateType") == Some("Manual") {
        return false;
    }
    let sample = w.area[SPACE].sensor_samples.get(&id);
    if w.dom.class_name(id) != "ControllerPartSensor" {
        return sample.is_some();
    }
    let Some(part) = w.dom.parent(id) else {
        return false;
    };
    let Some(sample) = sample else {
        return true;
    };
    let watched = w
        .signals
        .has_connections(&SignalKey::event(id, "OnSensorOutputChanged"));
    let resting = !w.is_client && w.dom.bool_property(part, "Anchored") == Some(true);
    sample.search != search(w, id)
        || sample.frame != w.scheduler.frame()
            && !(watched && resting && sample.pose == parent_pose(w, id))
}

/// Recompute the sensor's outputs from its parent part and fire the output
/// event if any value changed.
fn recompute(lua: &Lua, id: InstanceId) -> ApiResult<bool> {
    let (start, changed) = with_world(lua, |w| {
        let values = computed(w, id);
        let sample = sample(w, id);
        if !w.dom.is_destroyed(id) {
            w.area[SPACE].sensor_samples.insert(id, sample);
        }
        let start = w.dom.journal().end();
        let mut changed = false;
        for (name, value) in outputs_of(w, id).iter().zip(values) {
            if stored(w, id, name).as_ref() != Some(&value) {
                w.dom.set_property_by_name(id, name, value)?;
                changed = true;
            }
        }
        Ok::<_, DomError>((start, changed))
    })
    .map_err(ScriptError::from)?;
    if !changed {
        return Ok(false);
    }
    dispatch(lua, start);
    fire(lua, &SignalKey::event(id, "OnSensorOutputChanged"), &[]);
    Ok(true)
}

pub(crate) fn update(lua: &Lua, id: InstanceId) {
    let live = with_world(lua, |w| {
        !w.dom.is_destroyed(id) && w.dom.enum_item_property(id, "UpdateType") != Some("Manual")
    });
    if live && let Err(error) = recompute(lua, id) {
        tracing::warn!("could not update a sensor: {error}");
    }
}

pub(crate) fn first(lua: &Lua, id: InstanceId) {
    let unsensed = with_world(lua, |w| {
        w.is_client && w.dom.class_name(id) == "ControllerPartSensor"
    });
    if !unsensed {
        update(lua, id);
    }
}

fn constraint_reading(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    match (w.dom.class_name(id), name) {
        ("AnimationConstraint", "Active") if w.physics.awaits_soft_joint(&w.dom, id) => {
            Some(Value::Bool(false))
        }
        ("WeldConstraint" | "RigidConstraint" | "AnimationConstraint", "Active") => {
            rook_physics::joints::reported_active(&w.dom, id)
                .map(Value::Bool)
                .or_else(|| stored(w, id, name))
        }
        ("TorsionSpringConstraint", "CurrentAngle") => {
            rook_physics::joints::idle_torsion_angle(&w.dom, id)
                .map(Value::Float32)
                .or_else(|| stored(w, id, name))
        }
        _ => None,
    }
}

/// Even Manual reads must use the derived-property path. A cached plain
/// read would bypass recomputation after switching modes or on another
/// sensor of the same class.
pub(crate) fn on_read(lua: &Lua, id: InstanceId, name: &str) -> ApiResult<Option<Value>> {
    if let Some(value) = with_world(lua, |w| constraint_reading(w, id, name)) {
        return Ok(Some(value));
    }
    if !with_world(lua, |w| is_output(w, id, name)) {
        return Ok(None);
    }
    if with_world(lua, |w| due(w, id)) {
        recompute(lua, id)?;
    }
    Ok(with_world(lua, |w| stored(w, id, name)))
}

pub(crate) fn before_write(lua: &Lua, id: InstanceId, name: &str) -> Option<Value> {
    with_world(lua, |w| is_output(w, id, name).then(|| stored(w, id, name))).flatten()
}

/// Fire the output-changed event after a script writes a sensor's output
/// property to a different value.
pub(crate) fn on_write(lua: &Lua, id: InstanceId, name: &str, before: &Value) {
    with_world(lua, |w| {
        if PART_OUTPUTS.contains(&name) && !w.dom.is_destroyed(id) {
            let sample = sample(w, id);
            w.area[SPACE].sensor_samples.insert(id, sample);
        }
    });
    if with_world(lua, |w| stored(w, id, name)).as_ref() != Some(before) {
        fire(lua, &SignalKey::event(id, "OnSensorOutputChanged"), &[]);
    }
}

fn sense(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if with_world(lua, |w| !outputs_of(w, this).is_empty()) {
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

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("SensorBase", "Sense") => sense,
        ("FluidForceSensor", "EvaluateAsync") => evaluate_async,
        _ => return None,
    })
}
