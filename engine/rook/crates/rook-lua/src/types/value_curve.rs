use mlua::{
    Lua, MetaMethod, MultiValue, UserData, UserDataFields, UserDataMethods, UserDataRef,
    Value as LuaValue,
};

use rook_types::Value;

use crate::runtime::ctx::args::{Num, cast_name, number_of, type_name as lua_type_name};
use crate::types::enums::{enum_item, item_value};
use crate::types::err;
use crate::types::float_curve::{INTERPOLATION_ENUM, interpolation_value};

pub(crate) type CurveValue = Option<Value>;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValueKey {
    pub(crate) time: f64,
    pub(crate) value: CurveValue,
    pub(crate) interpolation: u32,
    pub(crate) left_tangent: Option<f64>,
    pub(crate) right_tangent: Option<f64>,
}

impl ValueKey {
    pub(crate) fn is_cubic(&self) -> bool {
        self.interpolation == interpolation_value("Cubic")
    }
}

pub(crate) fn type_name(value: &CurveValue) -> &'static str {
    match value {
        None => "nil",
        Some(value) => match value {
            Value::Bool(_) => "boolean",
            Value::Float32(_) | Value::Float64(_) | Value::Int32(_) | Value::Int64(_) => "number",
            Value::String(_) | Value::BinaryString(_) => "string",
            Value::Vector2(_) => "Vector2",
            Value::Vector3(_) => "Vector3",
            Value::CFrame(_) | Value::OptionalCFrame(_) => "CFrame",
            Value::Color3(_) | Value::Color3uint8(_) => "Color3",
            Value::BrickColor(_) => "BrickColor",
            Value::UDim(_) => "UDim",
            Value::UDim2(_) => "UDim2",
            Value::NumberRange(_) => "NumberRange",
            Value::NumberSequence(_) => "NumberSequence",
            Value::ColorSequence(_) => "ColorSequence",
            Value::Rect(_) => "Rect",
            Value::Font(_) => "Font",
            Value::Enum(_) | Value::EnumItem { .. } => "EnumItem",
            Value::Ray(_) => "Ray",
            Value::Region3(_) => "Region3",
            Value::Region3int16(_) => "Region3int16",
            Value::Vector3int16(_) => "Vector3int16",
            Value::Vector2int16(_) => "Vector2int16",
            Value::Ref(_) | Value::RemoteRef(_) => "Instance",
            Value::Content(_) => "Content",
            Value::ContentId(_) => "ContentId",
            Value::PhysicalProperties(_) => "PhysicalProperties",
            Value::Faces(_) => "Faces",
            Value::Axes(_) => "Axes",
            Value::Tags(_) => "Tags",
            Value::SharedString(_) => "SharedString",
            Value::UniqueId(_) => "UniqueId",
            Value::SecurityCapabilities(_) => "SecurityCapabilities",
            Value::MaterialColors(_) => "MaterialColors",
            Value::NetAssetRef(_) => "NetAssetRef",
            Value::Attributes(_) => "Attributes",
        },
    }
}

pub(crate) fn curve_value(v: &LuaValue) -> mlua::Result<CurveValue> {
    use crate::runtime::ctx::convert::{datatype_value, from_lua_vector};
    Ok(match v {
        LuaValue::Nil => None,
        LuaValue::Boolean(b) => Some(Value::Bool(*b)),
        LuaValue::Integer(_) | LuaValue::Number(_) => {
            Some(Value::Float64(number_of(v).unwrap_or(0.0)))
        }
        LuaValue::String(s) => Some(Value::String(s.to_string_lossy())),
        LuaValue::Vector(vector) => Some(Value::Vector3(from_lua_vector(*vector))),
        LuaValue::UserData(u) => {
            if let Ok(item) = u.borrow::<crate::types::enums::LEnumItem>() {
                return Ok(Some(Value::EnumItem {
                    enum_type: item.enum_name().to_owned(),
                    value: item.value,
                }));
            }
            match datatype_value(u) {
                Some(
                    v @ (Value::UDim(_)
                    | Value::UDim2(_)
                    | Value::BrickColor(_)
                    | Value::Color3(_)
                    | Value::Vector2(_)
                    | Value::CFrame(_)
                    | Value::NumberSequence(_)
                    | Value::ColorSequence(_)
                    | Value::NumberRange(_)
                    | Value::Rect(_)
                    | Value::Font(_)),
                ) => Some(v),
                _ => {
                    return Err(err(format!(
                        "{} is not a supported value type",
                        lua_type_name(v)
                    )));
                }
            }
        }
        other => {
            return Err(err(format!(
                "{} is not a supported value type",
                lua_type_name(other)
            )));
        }
    })
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LValueCurveKey(pub(crate) ValueKey);

impl UserData for LValueCurveKey {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "ValueCurveKey");
        f.add_field_method_get("Time", |_, t| Ok(t.0.time));
        f.add_field_method_get("Value", |lua, t| match &t.0.value {
            Some(value) => crate::runtime::ctx::convert::to_lua(lua, value, None),
            None => Ok(LuaValue::Nil),
        });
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
            t.0.value = curve_value(&v)?;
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
            }
            Ok(())
        });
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
            "ValueCurveKey",
            crate::types::members::Wording::Quoted,
        );
        m.add_meta_method(MetaMethod::Eq, |_, t, o: UserDataRef<Self>| Ok(t.0 == o.0));
    }
}

fn value_curve_key_new(lua: &Lua, args: MultiValue) -> mlua::Result<LValueCurveKey> {
    let args = args.into_vec();
    let get = |i: usize| args.get(i).cloned().unwrap_or(LuaValue::Nil);
    let interpolation = match get(2) {
        LuaValue::Nil => interpolation_value("Constant"),
        v => item_value(lua, &v, INTERPOLATION_ENUM).ok_or_else(|| {
            err(format!(
                "Unable to cast {} to {INTERPOLATION_ENUM}",
                cast_name(&v)
            ))
        })?,
    };
    Ok(LValueCurveKey(ValueKey {
        time: number_of(&get(0)).unwrap_or(0.0),
        value: curve_value(&get(1))?,
        interpolation,
        left_tangent: None,
        right_tangent: None,
    }))
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let t = lua.create_table()?;
    t.set("new", lua.create_function(value_curve_key_new)?)?;
    lua.globals().set("ValueCurveKey", t)
}
