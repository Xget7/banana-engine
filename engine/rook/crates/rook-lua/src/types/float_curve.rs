//! FloatCurveKey: a time-value pair used by FloatCurve instances
//! (creator-docs FloatCurveKey).
//!
//! The interpolation mode belongs to the segment that starts at a key, so
//! each key carries its own mode, plus optional left and right tangents for
//! cubic segments.

use mlua::{
    FromLua, Lua, MetaMethod, MultiValue, UserData, UserDataFields, UserDataMethods, UserDataRef,
    Value as LuaValue,
};

use crate::runtime::ctx::args::{Num, cast_name};
use crate::types::enums::{enum_item, item_value};
use crate::types::err;

/// `Enum.KeyInterpolationMode`'s item values, from the Creator Hub enum page
/// (Constant 0, Linear 1, Cubic 2). Looked up by name so a database change
/// cannot silently renumber them.
pub(crate) fn interpolation_value(name: &str) -> u32 {
    rook_reflection::database()
        .enum_by_name("KeyInterpolationMode")
        .and_then(|e| e.item_value(name))
        .expect("KeyInterpolationMode is in the API dump")
}

pub(crate) const INTERPOLATION_ENUM: &str = "KeyInterpolationMode";

/// One key of a FloatCurve, copied by value.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FloatKey {
    pub(crate) time: f64,
    pub(crate) value: f64,
    pub(crate) interpolation: u32,
    pub(crate) left_tangent: Option<f64>,
    pub(crate) right_tangent: Option<f64>,
    pub(crate) sampling_left_tangent: Option<f64>,
    pub(crate) sampling_right_tangent: Option<f64>,
}

impl PartialEq for FloatKey {
    fn eq(&self, other: &Self) -> bool {
        self.time == other.time
            && self.value == other.value
            && self.interpolation == other.interpolation
            && self.left_tangent == other.left_tangent
            && self.right_tangent == other.right_tangent
    }
}

impl FloatKey {
    pub(crate) fn new(time: f64, value: f64, interpolation: u32) -> Self {
        Self {
            time: f64::from(time as f32),
            value,
            interpolation,
            left_tangent: None,
            right_tangent: None,
            sampling_left_tangent: None,
            sampling_right_tangent: None,
        }
    }

    pub(crate) fn is_cubic(&self) -> bool {
        self.interpolation == interpolation_value("Cubic")
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LFloatCurveKey(pub(crate) FloatKey);

impl UserData for LFloatCurveKey {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "FloatCurveKey");
        f.add_field_method_get("Time", |_, t| Ok(t.0.time));
        f.add_field_method_get("Value", |_, t| Ok(t.0.value));
        f.add_field_method_get("Interpolation", |lua, t| {
            enum_item(lua, INTERPOLATION_ENUM, t.0.interpolation)
        });
        f.add_field_method_get("LeftTangent", |_, t| Ok(t.0.left_tangent));
        f.add_field_method_get("RightTangent", |_, t| Ok(t.0.right_tangent));

        f.add_field_method_set("Time", |_, t, v: Num| {
            t.0.time = f64::from(v.0 as f32);
            Ok(())
        });
        f.add_field_method_set("Value", |_, t, v: Num| {
            t.0.value = v.0;
            Ok(())
        });
        f.add_field_method_set("Interpolation", |lua, t, v: LuaValue| {
            let Some(mode) = item_value(lua, &v, INTERPOLATION_ENUM) else {
                return Err(err(format!(
                    "Unable to cast {} to {INTERPOLATION_ENUM}",
                    cast_name(&v)
                )));
            };
            t.0.interpolation = mode;
            if !t.0.is_cubic() {
                t.0.right_tangent = None;
                t.0.sampling_right_tangent = None;
            }
            Ok(())
        });
        f.add_field_method_set("LeftTangent", |_, t, v: Option<Num>| {
            t.0.left_tangent = v.map(|n| n.0);
            t.0.sampling_left_tangent = t.0.left_tangent;
            Ok(())
        });
        f.add_field_method_set("RightTangent", |_, t, v: Option<Num>| {
            if !t.0.is_cubic() {
                return Err(err(
                    "RightTangent can only be set on a key with cubic interpolation",
                ));
            }
            t.0.right_tangent = v.map(|n| n.0);
            t.0.sampling_right_tangent = t.0.right_tangent;
            Ok(())
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        crate::types::members::add_unknown(
            m,
            "FloatCurveKey",
            crate::types::members::Wording::Quoted,
        );
        m.add_meta_method(MetaMethod::Eq, |_, t, o: UserDataRef<Self>| Ok(t.0 == o.0));
    }
}

fn float_curve_key_new(lua: &Lua, args: MultiValue) -> mlua::Result<LFloatCurveKey> {
    let args = args.into_vec();
    let get = |i: usize| args.get(i).cloned().unwrap_or(LuaValue::Nil);
    let interpolation = match get(2) {
        LuaValue::Nil => interpolation_value("Cubic"),
        v => item_value(lua, &v, INTERPOLATION_ENUM).ok_or_else(|| {
            err(format!(
                "Unable to cast {} to {INTERPOLATION_ENUM}",
                cast_name(&v)
            ))
        })?,
    };
    Ok(LFloatCurveKey(FloatKey::new(
        Num::from_lua(get(0), lua)?.0,
        Num::from_lua(get(1), lua)?.0,
        interpolation,
    )))
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let t = lua.create_table()?;
    t.set("new", lua.create_function(float_curve_key_new)?)?;
    lua.globals().set("FloatCurveKey", t)
}
