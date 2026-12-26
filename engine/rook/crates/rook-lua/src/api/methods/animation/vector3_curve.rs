//! Vector3Curve: a 3D curve that groups three FloatCurve children, one per
//! axis (creator-docs Vector3Curve). `X`, `Y` and `Z` find or create the
//! channel curve, and `GetValueAtTime` samples all three with the same
//! interpolation as FloatCurve.
//!
//! Where creator-docs leaves a detail open (a child of another class sharing
//! the channel name, a non-finite time), the choice is marked Inference in
//! docs/behavior/animation/vector3-curve.md.

use crate::characters_area::AT;
use mlua::Lua;
use rook_dom::InstanceId;

use super::RawMethod;
use super::float_curve;
use crate::api::methods::{mutate, ret_instance};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::world::World;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Vector3Curve", "GetValueAtTime") => get_value_at_time,
        ("Vector3Curve", "X") => x,
        ("Vector3Curve", "Y") => y,
        ("Vector3Curve", "Z") => z,
        _ => return None,
    })
}

/// The first direct child that is a FloatCurve named `axis`: creator-docs
/// defines each channel as exactly that, so a child of another class with
/// the same name is not a channel.
pub(super) fn channel_of(w: &World, curve: InstanceId, axis: &str) -> Option<InstanceId> {
    w.dom
        .children(curve)
        .iter()
        .copied()
        .find(|&child| w.dom.is_a(child, "FloatCurve") && w.dom.name(child) == axis)
}

/// `X`, `Y` or `Z`: the channel curve, created empty and parented when none
/// exists (creator-docs).
pub(super) fn channel(lua: &Lua, this: InstanceId, axis: &str) -> ApiResult<Outcome> {
    let id = match with_world(lua, |w| channel_of(w, this, axis)) {
        Some(id) => id,
        None => mutate(lua, |w| {
            let id = w.dom.create_by_name("FloatCurve")?;
            w.dom.set_name(id, axis.to_owned())?;
            w.dom.set_parent(id, Some(this))?;
            Ok(id)
        })?,
    };
    ret_instance(lua, Some(id))
}

fn x(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    channel(lua, this, "X")
}

fn y(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    channel(lua, this, "Y")
}

fn z(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    channel(lua, this, "Z")
}

/// Samples the X, Y and Z channels at `time` and returns them as a Luau array
/// of three entries. A missing channel, or one with no key, leaves its entry
/// nil (creator-docs).
fn get_value_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = a.number(0)?;
    // A NaN time is unordered against every key, and the sampler assumes an
    // ordered time, so no channel has a value (Inference: creator-docs does
    // not define a NaN time).
    let values = if time.is_nan() {
        [None, None, None]
    } else {
        with_world(lua, |w| {
            ["X", "Y", "Z"].map(|axis| {
                channel_of(w, this, axis)
                    .and_then(|curve| float_curve::sample(w.area[AT].float_curves.get(curve), time))
            })
        })
    };
    let table = lua.create_table_with_capacity(3, 0)?;
    for (index, value) in values.into_iter().enumerate() {
        if let Some(value) = value {
            table.raw_set(index + 1, value)?;
        }
    }
    Outcome::ret(lua, table)
}
