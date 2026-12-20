//! RotationCurveKey: a time-CFrame pair used by RotationCurve instances
//! (creator-docs RotationCurveKey).
//!
//! The interpolation mode belongs to the segment that starts at a key, so
//! each key carries its own mode, plus optional left and right tangents for
//! cubic segments.

use mlua::{
    FromLua, Lua, MetaMethod, MultiValue, UserData, UserDataFields, UserDataMethods, UserDataRef,
    Value as LuaValue,
};
use rook_types::CFrame;

use crate::runtime::ctx::args::{Num, cast_name};
use crate::types::LCFrame;
use crate::types::enums::{enum_item, item_value};
use crate::types::err;
use crate::types::float_curve::{INTERPOLATION_ENUM, interpolation_value};

/// One key of a RotationCurve, copied by value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RotationKey {
    pub(crate) time: f64,
    pub(crate) value: CFrame,
    pub(crate) interpolation: u32,
    pub(crate) left_tangent: Option<f64>,
    pub(crate) right_tangent: Option<f64>,
}

impl RotationKey {
    pub(crate) fn new(time: f64, value: CFrame, interpolation: u32) -> Self {
        Self {
            time,
            value,
            interpolation,
            left_tangent: None,
            right_tangent: None,
        }
    }

    pub(crate) fn is_cubic(&self) -> bool {
        self.interpolation == interpolation_value("Cubic")
    }
}

/// The CFrame inside a `CFrame` userdata, if `v` is one.
fn frame_of(v: &LuaValue) -> Option<CFrame> {
    let LuaValue::UserData(ud) = v else {
        return None;
    };
    ud.borrow::<LCFrame>().ok().map(|c| c.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LRotationCurveKey(pub(crate) RotationKey);

impl UserData for LRotationCurveKey {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "RotationCurveKey");
        f.add_field_method_get("Time", |_, t| Ok(t.0.time));
        f.add_field_method_get("Value", |_, t| Ok(LCFrame(t.0.value)));
        f.add_field_method_get("Interpolation", |lua, t| {
            enum_item(lua, INTERPOLATION_ENUM, t.0.interpolation)
        });
        f.add_field_method_get("LeftTangent", |_, t| Ok(t.0.left_tangent));
        f.add_field_method_get("RightTangent", |_, t| Ok(t.0.right_tangent));

        f.add_field_method_set("Time", |_, t, v: Num| {
            t.0.time = v.0;
            Ok(())
        });
        f.add_field_method_set("Value", |_, t, v: LuaValue| {
            let Some(frame) = frame_of(&v) else {
                return Err(err(format!("Unable to cast {} to CFrame", cast_name(&v))));
            };
            t.0.value = frame;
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
            // Creator Hub: changing to a non-cubic mode clears the right
            // tangent, because only cubic segments use one.
            if !t.0.is_cubic() {
                t.0.right_tangent = None;
            }
            Ok(())
        });
        // Creator Hub: a left tangent is allowed on any key, because the
        // preceding segment may be cubic.
        f.add_field_method_set("LeftTangent", |_, t, v: Option<Num>| {
            t.0.left_tangent = v.map(|n| n.0);
            Ok(())
        });
        f.add_field_method_set("RightTangent", |_, t, v: Option<Num>| {
            if !t.0.is_cubic() {
                return Err(err(
                    "RightTangent can only be set on a key with cubic interpolation",
                ));
            }
            t.0.right_tangent = v.map(|n| n.0);
            Ok(())
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        crate::types::members::add_unknown(
            m,
            "RotationCurveKey",
            crate::types::members::Wording::Quoted,
        );
        m.add_meta_method(MetaMethod::Eq, |_, t, o: UserDataRef<Self>| Ok(t.0 == o.0));
    }
}

fn rotation_curve_key_new(lua: &Lua, args: MultiValue) -> mlua::Result<LRotationCurveKey> {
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
    let value = get(1);
    let Some(frame) = frame_of(&value) else {
        return Err(err(format!(
            "Unable to cast {} to CFrame",
            cast_name(&value)
        )));
    };
    Ok(LRotationCurveKey(RotationKey::new(
        Num::from_lua(get(0), lua)?.0,
        frame,
        interpolation,
    )))
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let t = lua.create_table()?;
    t.set("new", lua.create_function(rotation_curve_key_new)?)?;
    lua.globals().set("RotationCurveKey", t)
}
