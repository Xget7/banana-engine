//! RunService's fixed-step bindings and server-authority prediction members
//! (creator-docs RunService:BindToSimulation, BindToAnimation,
//! BindToAnimationParallel, BindToSimulationParallel, GetPredictionStatus,
//! IsResimulating, SetPredictionMode).
//!
//! Rook's simulation is one thread: parallel bindings run in the same phase
//! after the serial ones, ordered by priority. Frequencies divide Rook's
//! 60 Hz fixed step (`StepFrequency`); the accumulator lets each binding fire
//! at its own cadence with the fixed interval as its delta time.

use mlua::{Function, Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;
use rustc_hash::FxHashMap;

use crate::api::methods::RawMethod;
use crate::api::signal::LConnection;
use crate::runtime::ctx::args::{Args, number_of, type_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::{ConnectionId, SignalKey, SignalKind};
use crate::runtime::world::{Handler, MessageType};
use crate::types::enums::enum_item;

#[derive(Debug, Default)]
pub(crate) struct RunServiceState {
    pub(crate) bindings: Vec<Binding>,
    next_order: u64,
    pub(crate) prediction_modes: FxHashMap<InstanceId, u32>,
}

#[derive(Debug)]
pub(crate) struct Binding {
    connection: ConnectionId,
    function: Function,
    animation: bool,
    parallel: bool,
    frequency: u32,
    priority: i32,
    order: u64,
    accumulator: f64,
}

/// Seconds between invocations for each `Enum.StepFrequency` item:
/// Hz60=0, Hz30=1, Hz15=2, Hz10=3, Hz5=4, Hz1=5.
fn interval(frequency: u32) -> f64 {
    match frequency {
        1 => 1.0 / 30.0,
        2 => 1.0 / 15.0,
        3 => 1.0 / 10.0,
        4 => 1.0 / 5.0,
        5 => 1.0,
        // Hz60 and any value outside the enum fall back to the default.
        _ => 1.0 / 60.0,
    }
}

fn int_arg(a: &Args, i: usize, default: i32) -> ApiResult<i32> {
    match a.get(i) {
        LuaValue::Nil => Ok(default),
        v => number_of(v)
            .map(|n| n.round() as i32)
            .ok_or_else(|| ScriptError(format!("Unable to cast {} to int", type_name(v)))),
    }
}

fn bind(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
    animation: bool,
    parallel: bool,
) -> ApiResult<Outcome> {
    let func = a.function(0)?;
    let frequency = match a.get(1) {
        LuaValue::Nil => 0, // Creator Hub docs: defaults to StepFrequency.Hz60.
        _ => a.enum_value(lua, 1, "StepFrequency")?,
    };
    if frequency > 5 {
        return Err(ScriptError(format!(
            "Invalid value {frequency} for enum StepFrequency"
        )));
    }
    let priority = int_arg(a, 2, 2000)?;
    if parallel {
        let from_actor = crate::api::scripts::calling_script(lua).is_some_and(|script| {
            with_world(lua, |w| {
                w.dom
                    .ancestors(script)
                    .any(|ancestor| w.dom.class_name(ancestor) == "Actor")
            })
        });
        if !from_actor {
            let method = if animation {
                "BindToAnimationParallel"
            } else {
                "BindToSimulationParallel"
            };
            return Err(ScriptError(format!(
                "{method} can only be called from a script that is a descendant of an Actor"
            )));
        }
    }
    let connection = with_world(lua, |w| {
        let connection = w.signals.connect(
            SignalKey {
                instance: this,
                kind: SignalKind::RunBinding,
            },
            Handler::Call(func.clone()),
            false,
        );
        let order = w.run_service.next_order + 1;
        w.run_service.next_order = order;
        w.run_service.bindings.push(Binding {
            connection,
            function: func,
            animation,
            parallel,
            frequency,
            priority,
            order,
            accumulator: 0.0,
        });
        connection
    });
    Outcome::ret(lua, LConnection(connection))
}

fn bind_animation(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    bind(lua, this, a, true, false)
}

fn bind_simulation(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    bind(lua, this, a, false, false)
}

fn bind_animation_parallel(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    bind(lua, this, a, true, true)
}

fn bind_simulation_parallel(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    bind(lua, this, a, false, true)
}

/// Advance the bindings of one phase by `dt` and invoke the ones now due,
/// serial before parallel, lower priority first. Each fires on its own
/// thread, with a fixed interval as its delta time.
fn step_phase(lua: &Lua, animation: bool, dt: f64) {
    let due: Vec<(u8, i32, u64, ConnectionId, Function, f64)> = with_world(lua, |w| {
        let w = &mut *w;
        let connected = |id: ConnectionId| w.signals.is_connected(id);
        w.run_service.bindings.retain(|b| connected(b.connection));
        let mut due = Vec::new();
        for binding in &mut w.run_service.bindings {
            if binding.animation != animation {
                continue;
            }
            let step = interval(binding.frequency);
            binding.accumulator += dt;
            let mut calls = 0;
            while binding.accumulator + 1e-9 >= step && calls < 1000 {
                binding.accumulator -= step;
                calls += 1;
                due.push((
                    u8::from(binding.parallel),
                    binding.priority,
                    binding.order,
                    binding.connection,
                    binding.function.clone(),
                    step,
                ));
            }
        }
        due.sort_by_key(|(parallel, priority, order, ..)| (*parallel, *priority, *order));
        due
    });
    for (_, _, _, connection, function, step) in due {
        let live = with_world(lua, |w| w.signals.is_connected(connection));
        if !live {
            continue;
        }
        if let Err(e) = crate::runtime::threads::spawn(lua, function, step) {
            with_world(lua, |w| {
                w.push_log(
                    MessageType::Error,
                    crate::runtime::ctx::lua_error_message(&e),
                );
            });
        }
    }
}

pub(crate) fn step_animation(lua: &Lua, dt: f64) {
    step_phase(lua, true, dt);
}

pub(crate) fn step_simulation(lua: &Lua, dt: f64) {
    step_phase(lua, false, dt);
}

fn get_prediction_status(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let context = a.instance(0)?;
    let (alive, is_client, mode) = with_world(lua, |w| {
        let alive = w
            .dom
            .get(context)
            .is_some_and(|instance| !instance.is_destroyed());
        let mode = w
            .run_service
            .prediction_modes
            .get(&context)
            .copied()
            .or_else(|| w.dom.enum_property(context, "PredictionMode"))
            .unwrap_or(0);
        (alive, w.is_client, mode)
    });
    // Authoritative=0, Predicted=1, None=2.
    let status = if !alive {
        2
    } else if !is_client {
        0
    } else {
        match mode {
            1 => 1,
            _ => 2,
        }
    };
    Outcome::ret(lua, enum_item(lua, "PredictionStatus", status)?)
}

fn is_resimulating(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    // Rook has no client rollback/resimulation pass; bindings never replay.
    Outcome::ret(lua, false)
}

fn set_prediction_mode(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let context = a.instance(0)?;
    let mode = a.enum_value(lua, 1, "PredictionMode")?;
    // On the authoritative server this call is a no-op (creator-docs
    // release notes 738); clients record the mode and report its status.
    if with_world(lua, |w| w.is_client) {
        with_world(lua, |w| {
            if w.dom.get(context).is_some() {
                w.run_service.prediction_modes.insert(context, mode);
                let _ = w
                    .dom
                    .set_property_by_name(context, "PredictionMode", Value::Enum(mode));
            }
        });
    }
    Outcome::ret(lua, ())
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("RunService", "BindToAnimation") => bind_animation,
        ("RunService", "BindToAnimationParallel") => bind_animation_parallel,
        ("RunService", "BindToSimulation") => bind_simulation,
        ("RunService", "BindToSimulationParallel") => bind_simulation_parallel,
        ("RunService", "GetPredictionStatus") => get_prediction_status,
        ("RunService", "IsResimulating") => is_resimulating,
        ("RunService", "SetPredictionMode") => set_prediction_mode,
        _ => return None,
    })
}
