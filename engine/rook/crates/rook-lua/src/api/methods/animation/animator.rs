//! Animator's methods beyond loading and playing tracks:
//! `GetTrackByAnimationId`, `StepAnimations` and `ApplyJointVelocities`
//! (docs/behavior/characters/animation.md).

use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;

use crate::animation::ClipKey;
use crate::api::methods::script_context::require_capability;
use crate::api::methods::{RawMethod, ret_instance};
use crate::runtime::ctx::args::{Args, format_number};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "Animator" {
        return None;
    }
    Some(match name {
        "GetTrackByAnimationId" => get_track_by_animation_id,
        "StepAnimations" => step_animations,
        "ApplyJointVelocities" => apply_joint_velocities,
        _ => return None,
    })
}

/// `GetTrackByAnimationId(animationId)`: the first loaded, undestroyed
/// track on this Animator whose Animation had that id when loaded, or nil
/// (creator-docs Animator). Stopped tracks remain loaded until destroyed.
fn get_track_by_animation_id(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = match a.get(0) {
        LuaValue::String(s) => s.to_string_lossy().trim().to_owned(),
        LuaValue::Integer(n) => n.to_string(),
        LuaValue::Number(n) => format_number(*n),
        _ => return Err(a.cast_error(0, "ContentId")),
    };
    let found = with_world(lua, |w| {
        if w.dom.is_destroyed(this) {
            return None;
        }
        let tracks = &w.animation;
        (tracks.tracks_of(&w.dom, this).into_iter()).find(|&t| {
            tracks.tracks.get(&t).is_some_and(|track| {
                track.animation_id == id && !matches!(track.clip, Some(ClipKey::Registered(_)))
            })
        })
    });
    ret_instance(lua, found)
}

/// `StepAnimations(deltaTime)`: advance and pose this Animator's tracks
/// by `deltaTime`, firing what they reach. Measured: game scripts are
/// denied, even though the API dump lists no Security level.
fn step_animations(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "StepAnimations")?;
    let dt = a.number(0)?;
    let events = with_world(lua, |w| {
        if w.dom.is_destroyed(this) {
            return Vec::new();
        }
        let w = &mut *w;
        crate::animation::step_animator(&mut w.dom, &mut w.animation, this, dt)
    });
    crate::api::methods::animation::fire_events(lua, events);
    Outcome::ret(lua, ())
}

/// `ApplyJointVelocities(motors)`: apply the playing tracks' relative
/// velocities to each Motor6D's Part1, in the given order.
fn apply_joint_velocities(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let motors = motor_list(lua, a)?;
    with_world(lua, |w| {
        let w = &mut *w;
        crate::animation::apply_joint_velocities(
            &mut w.dom,
            &w.physics,
            &w.animation,
            this,
            &motors,
        );
    });
    Outcome::ret(lua, ())
}

fn motor_list(lua: &Lua, a: &Args) -> ApiResult<Vec<InstanceId>> {
    let list = match a.get(0) {
        LuaValue::Nil => return Err(a.missing(0)),
        LuaValue::Table(list) if list.is_empty() || !list.raw_get::<LuaValue>(1)?.is_nil() => list,
        _ => return Err(ScriptError("motors must be an array.".into())),
    };
    let mut motors = Vec::new();
    for (index, value) in list.sequence_values::<LuaValue>().enumerate() {
        let motor = match &value? {
            LuaValue::UserData(ud) => ud
                .borrow::<crate::api::instance::LuaInstance>()
                .ok()
                .map(|inst| inst.0)
                .filter(|&id| with_world(lua, |w| w.dom.is_a(id, "Motor6D"))),
            _ => None,
        };
        motors.push(motor.ok_or_else(|| {
            ScriptError(format!("Value at index {} was not a Motor6D.", index + 1))
        })?);
    }
    Ok(motors)
}
