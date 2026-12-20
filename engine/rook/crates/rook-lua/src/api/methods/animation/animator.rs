//! Animator's methods beyond loading and playing tracks:
//! `GetTrackByAnimationId`, `StepAnimations` and `ApplyJointVelocities`
//! (docs/behavior/characters/animation.md).

use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;

use crate::api::methods::{RawMethod, ret_instance};
use crate::runtime::ctx::args::{Args, cast_name, format_number};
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
            tracks
                .tracks
                .get(&t)
                .is_some_and(|track| track.animation_id == id)
        })
    });
    ret_instance(lua, found)
}

/// `StepAnimations(deltaTime)`: advance and pose this Animator's tracks
/// by `deltaTime`, firing what they reach. Studio allows it only to the
/// command bar and plugins; ordinary game scripts are denied even though
/// the API dump lists no Security level (creator-docs Animator.StepAnimations).
fn step_animations(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !may_step_animations(lua) {
        return Err(ScriptError(
            "The current thread cannot call 'StepAnimations' (lacking capability Plugin)".into(),
        ));
    }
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

/// Whether the current thread is the command bar or runs as compiled
/// Roblox code (the identity plugins have in Rook). The command bar's
/// environment is the one `run_source_in` keeps under `rook.env.CommandBar`.
fn may_step_animations(lua: &Lua) -> bool {
    if crate::api::scripts::caller_is_core(lua) {
        return true;
    }
    let Ok(Some(bar)) = lua.named_registry_value::<Option<Table>>("rook.env.CommandBar") else {
        return false;
    };
    let bar = bar.to_pointer();
    for level in 0.. {
        let env = lua.inspect_stack(level, |d| {
            let rook = d
                .source()
                .source
                .is_some_and(|s| s.trim_start_matches('=').starts_with("[rook]"));
            (!rook).then(|| d.function().environment()).flatten()
        });
        match env {
            None => return false,
            Some(Some(env)) => return env.to_pointer() == bar,
            Some(None) => {}
        }
    }
    false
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
    let LuaValue::Table(list) = a.get(0) else {
        return Err(match a.get(0) {
            LuaValue::Nil => a.missing(0),
            v => ScriptError(format!("Unable to cast {} to Array", cast_name(v))),
        });
    };
    if list.raw_get::<LuaValue>(1)?.is_nil() && !list.is_empty() {
        return Err(ScriptError("Unable to cast Dictionary to Array".into()));
    }
    let mut motors = Vec::new();
    for value in list.sequence_values::<LuaValue>() {
        let LuaValue::UserData(ud) = value? else {
            return Err(ScriptError("Unable to cast value to Object".into()));
        };
        let Ok(inst) = ud.borrow::<crate::api::instance::LuaInstance>() else {
            return Err(ScriptError("Unable to cast value to Object".into()));
        };
        let id = inst.0;
        if !with_world(lua, |w| w.dom.is_a(id, "Motor6D")) {
            return Err(ScriptError(
                "ApplyJointVelocities expects an array of Motor6D instances".into(),
            ));
        }
        motors.push(id);
    }
    Ok(motors)
}
