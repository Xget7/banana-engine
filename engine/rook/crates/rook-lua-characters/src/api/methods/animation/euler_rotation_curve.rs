//! EulerRotationCurve: a 3D rotation curve that groups three FloatCurve
//! children, one per Euler angle (creator-docs EulerRotationCurve). `X`,
//! `Y` and `Z` find or create the channel curve, `GetAnglesAtTime` samples
//! all three, and `GetRotationAtTime` composes them in `RotationOrder`.
//!
//! Where creator-docs leaves a detail open (a non-finite time, an empty
//! channel), the choice is marked Inference in
//! docs/behavior/animation/euler-rotation-curve.md.

use crate::characters_area::AT;
use glam::{EulerRot, Mat3, Vec3};
use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::CFrame;

use super::RawMethod;
use super::float_curve;
use super::vector3_curve::{channel, channel_of};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::types::LCFrame;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("EulerRotationCurve", "GetAnglesAtTime") => get_angles_at_time,
        ("EulerRotationCurve", "GetRotationAtTime") => get_rotation_at_time,
        ("EulerRotationCurve", "X") => x,
        ("EulerRotationCurve", "Y") => y,
        ("EulerRotationCurve", "Z") => z,
        _ => return None,
    })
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

/// Samples the X, Y and Z channels at `time`: a Luau array of three entries,
/// nil where a channel is missing or has no key (creator-docs).
fn angles_at(lua: &Lua, this: InstanceId, time: f64) -> [Option<f64>; 3] {
    // A NaN time is unordered against every key, so no channel has a value
    // (Inference: creator-docs does not define a NaN time).
    if time.is_nan() {
        return [None, None, None];
    }
    with_world(lua, |w| {
        ["X", "Y", "Z"].map(|axis| {
            channel_of(w, this, axis)
                .and_then(|curve| float_curve::sample(w.area[AT].float_curves.get(curve), time))
        })
    })
}

fn get_angles_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = a.number(0)?;
    let angles = angles_at(lua, this, time);
    let table = lua.create_table_with_capacity(3, 0)?;
    for (index, angle) in angles.into_iter().enumerate() {
        if let Some(angle) = angle {
            table.raw_set(index + 1, angle)?;
        }
    }
    Outcome::ret(lua, table)
}

/// `Enum.RotationOrder`'s item values, from the Creator Hub enum page
/// (XYZ 0, XZY 1, YZX 2, YXZ 3, ZXY 4, ZYX 5).
fn euler_order(name: &str) -> (EulerRot, [usize; 3]) {
    match name {
        "XZY" => (EulerRot::XZY, [0, 2, 1]),
        "YZX" => (EulerRot::YZX, [1, 2, 0]),
        "YXZ" => (EulerRot::YXZ, [1, 0, 2]),
        "ZXY" => (EulerRot::ZXY, [2, 0, 1]),
        "ZYX" => (EulerRot::ZYX, [2, 1, 0]),
        _ => (EulerRot::XYZ, [0, 1, 2]),
    }
}

/// Composes the sampled angle for each axis in `RotationOrder`; a channel
/// with no value counts as zero (creator-docs).
fn get_rotation_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = a.number(0)?;
    let angles = angles_at(lua, this, time);
    let order = with_world(lua, |w| {
        w.dom
            .enum_item_property(this, "RotationOrder")
            .unwrap_or("XYZ")
    });
    let (rot, indices) = euler_order(order);
    let v = angles.map(|angle| angle.unwrap_or(0.0) as f32);
    let rotation = Mat3::from_euler(rot, v[indices[0]], v[indices[1]], v[indices[2]]);
    Outcome::ret(
        lua,
        LCFrame(CFrame {
            position: Vec3::ZERO,
            rotation,
        }),
    )
}
