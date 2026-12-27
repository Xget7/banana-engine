//! Binary value codec for `SerializationService:SerializeValue` and
//! `DeserializeValue`.
//!
//! Both directions enforce Creator Hub's documented limits: 100 nested
//! tables (the top-level table is level 1), 250,000 total table entries
//! and 4 MiB of variable-length data (string bytes, dictionary keys and
//! buffer bytes). Both directions charge the variable-length limit before
//! allocating for a string, key or buffer. Decoding also rejects empty,
//! truncated, malformed and trailing-byte buffers without trusting declared
//! lengths for allocation.

use mlua::{AnyUserData, IntoLua, Lua, Table, Value as LuaValue};
use rbx_types::{
    ColorSequence, ColorSequenceKeypoint, NumberSequence, NumberSequenceKeypoint,
    PhysicalProperties,
};
use rook_types::Value;

use crate::api::methods::instances::bindables::dictionary_key;
use crate::runtime::ctx::ScriptError;
use crate::types::enums::{LEnum, LEnumItem, LEnums, item_name, push_item};
use crate::types::gui::udim::LPath2DControlPoint;
use crate::types::opaque::{Opaque, PHYSICAL_PROPERTIES, opaque};
use crate::types::rotation_curve::LRotationCurveKey;
use crate::types::sequences::{LColorSequenceKeypoint, LNumberSequenceKeypoint};
use crate::types::tween_info::LTweenInfo;
use crate::types::{
    LAxes, LBrickColor, LCFrame, LCapabilities, LColor3, LColorSequence, LFaces, LFont,
    LNumberRange, LNumberSequence, LPhysicalProperties, LRay, LRect, LRegion3, LRegion3int16,
    LUDim, LUDim2, LVector2, LVector2int16, LVector3int16,
};

const TAG_NIL: u8 = 0x01;
pub(super) const TAG_STRING: u8 = 0x02;
pub(super) const TAG_BOOL: u8 = 0x03;
pub(super) const TAG_NUMBER: u8 = 0x06;
pub(super) const TAG_ARRAY: u8 = 0x07;
pub(super) const TAG_DICTIONARY: u8 = 0x08;
const TAG_UDIM: u8 = 0x09;
const TAG_UDIM2: u8 = 0x0a;
const TAG_RAY: u8 = 0x0b;
const TAG_FACES: u8 = 0x0c;
const TAG_AXES: u8 = 0x0d;
const TAG_BRICK_COLOR: u8 = 0x0e;
const TAG_COLOR3: u8 = 0x0f;
const TAG_VECTOR2: u8 = 0x10;
pub(super) const TAG_VECTOR3: u8 = 0x11;
const TAG_VECTOR2INT16: u8 = 0x12;
const TAG_VECTOR3INT16: u8 = 0x13;
const TAG_CFRAME: u8 = 0x14;
const TAG_ENUM_ITEM: u8 = 0x15;
const TAG_NUMBER_SEQUENCE: u8 = 0x17;
const TAG_NUMBER_SEQUENCE_KEYPOINT: u8 = 0x18;
const TAG_COLOR_SEQUENCE: u8 = 0x19;
const TAG_COLOR_SEQUENCE_KEYPOINT: u8 = 0x1a;
const TAG_NUMBER_RANGE: u8 = 0x1b;
const TAG_RECT: u8 = 0x1c;
const TAG_PHYSICAL_PROPERTIES: u8 = 0x1d;
const TAG_REGION3: u8 = 0x1f;
const TAG_REGION3INT16: u8 = 0x20;
const TAG_FONT: u8 = 0x21;
const TAG_SECURITY_CAPABILITIES: u8 = 0x22;
const TAG_PATH2D_CONTROL_POINT: u8 = 0x23;
const TAG_TWEEN_INFO: u8 = 0x24;
const TAG_BUFFER: u8 = 0x28;
const TAG_INSTANCE: u8 = 0x16;
const TAG_INSTANCE_REF: u8 = 0x25;
const UNREAD_TAGS: [u8; 6] = [0x04, 0x05, 0x1e, 0x26, 0x27, 0x2a];

pub(super) const MAX_DEPTH: usize = 100;
pub(super) const MAX_TABLE_ENTRIES: usize = 250_000;
pub(super) const MAX_VARIABLE_BYTES: usize = 4 * 1024 * 1024;

fn error(message: impl Into<String>) -> ScriptError {
    ScriptError(format!("SerializationService: {}", message.into()))
}

#[derive(Clone, Copy)]
pub(super) enum Direction {
    Serialize,
    Deserialize,
}

impl Direction {
    pub(super) fn error(self, message: impl std::fmt::Display) -> ScriptError {
        let method = match self {
            Direction::Serialize => "SerializeValue",
            Direction::Deserialize => "DeserializeValue",
        };
        ScriptError(format!("SerializationService:{method}: {message}"))
    }

    fn over_limit(self, limit: usize, kind: &str) -> ScriptError {
        self.error(format!("value has more than the maximum of {limit} {kind}"))
    }

    fn too_deep(self) -> ScriptError {
        self.error(format!(
            "value has tables nested deeper than the maximum of {MAX_DEPTH}"
        ))
    }

    fn too_many_entries(self) -> ScriptError {
        self.over_limit(MAX_TABLE_ENTRIES, "table entries")
    }

    fn charge_variable(self, used: &mut usize, bytes: usize) -> Result<(), ScriptError> {
        *used = used.saturating_add(bytes);
        if *used > MAX_VARIABLE_BYTES {
            return Err(self.over_limit(MAX_VARIABLE_BYTES, "bytes of strings, buffers and keys"));
        }
        Ok(())
    }
}

const WRITING: Direction = Direction::Serialize;
const READING: Direction = Direction::Deserialize;

fn end_of_buffer() -> ScriptError {
    ScriptError("Unexpected end of file while reading bytes".into())
}

fn length_past_end() -> ScriptError {
    ScriptError("VariantSerializer length exceeds remaining data".into())
}

fn nested_too_deep() -> ScriptError {
    ScriptError("VariantSerializer nesting exceeds the maximum depth".into())
}

fn compact_rotation(rotation: rbx_types::Matrix3) -> Option<u8> {
    let axis = |v: rbx_types::Vector3| {
        let index = match [v.x.abs(), v.y.abs(), v.z.abs()] {
            [1.0, 0.0, 0.0] => 0,
            [0.0, 1.0, 0.0] => 1,
            [0.0, 0.0, 1.0] => 2,
            _ => return None,
        };
        let negative = v.x + v.y + v.z < 0.0;
        Some(index + if negative { 3 } else { 0 })
    };
    let columns = rotation.transpose();
    let id = axis(columns.x)? * 6 + axis(columns.y)? + 1;
    axis(columns.z)?;
    rbx_types::Matrix3::from_basic_rotation_id(id)
        .is_ok()
        .then_some(id)
}

/// Serialize a Luau value into the measured binary value format.
pub(super) fn encode(lua: &Lua, value: &LuaValue) -> Result<Vec<u8>, ScriptError> {
    let mut encoder = Encoder {
        lua,
        out: Vec::new(),
        entries: 0,
        variable_bytes: 0,
        ancestors: Vec::new(),
    };
    encoder.value(value, 0)?;
    Ok(encoder.out)
}

struct Encoder<'a> {
    lua: &'a Lua,
    out: Vec<u8>,
    entries: usize,
    variable_bytes: usize,
    ancestors: Vec<usize>,
}

impl Encoder<'_> {
    fn value(&mut self, value: &LuaValue, depth: usize) -> Result<(), ScriptError> {
        match value {
            LuaValue::Nil | LuaValue::Thread(_) => {
                self.out.push(TAG_NIL);
                Ok(())
            }
            LuaValue::Boolean(boolean) => {
                self.out.push(TAG_BOOL);
                self.out.push(u8::from(*boolean));
                Ok(())
            }
            LuaValue::Integer(integer) => {
                self.number(*integer as f64);
                Ok(())
            }
            LuaValue::Number(number) => {
                self.number(*number);
                Ok(())
            }
            LuaValue::String(string) => {
                self.out.push(TAG_STRING);
                self.write_bytes(&string.as_bytes())
            }
            LuaValue::Vector(vector) => {
                self.out.push(TAG_VECTOR3);
                self.write_f32s(&[vector.x(), vector.y(), vector.z()]);
                Ok(())
            }
            LuaValue::UserData(userdata) => self.userdata(userdata),
            LuaValue::Buffer(buffer) => {
                self.out.push(TAG_BUFFER);
                self.write_bytes(&buffer.to_vec())
            }
            LuaValue::Table(table) => self.table(table, depth),
            _ => Err(WRITING.error("value contains a type that cannot be serialized")),
        }
    }

    fn userdata(&mut self, userdata: &AnyUserData) -> Result<(), ScriptError> {
        if let Ok(value) = userdata.borrow::<LVector2>() {
            self.out.push(TAG_VECTOR2);
            self.write_f32s(&[value.0.x(), value.0.y()]);
        } else if let Ok(value) = userdata.borrow::<LVector2int16>() {
            self.out.push(TAG_VECTOR2INT16);
            self.write_i16s(&[value.0.x, value.0.y]);
        } else if let Ok(value) = userdata.borrow::<LVector3int16>() {
            self.out.push(TAG_VECTOR3INT16);
            self.write_vector3int16(value.0);
        } else if let Ok(value) = userdata.borrow::<LColor3>() {
            self.out.push(TAG_COLOR3);
            self.write_f32s(&[value.0.r, value.0.g, value.0.b]);
        } else if let Ok(value) = userdata.borrow::<LUDim>() {
            self.out.push(TAG_UDIM);
            self.write_udim(value.0);
        } else if let Ok(value) = userdata.borrow::<LUDim2>() {
            self.out.push(TAG_UDIM2);
            self.write_udim2(value.0);
        } else if let Ok(value) = userdata.borrow::<LRect>() {
            self.out.push(TAG_RECT);
            let (min, max) = (value.0.min, value.0.max);
            self.write_f32s(&[min.x, min.y, max.x, max.y]);
        } else if let Ok(value) = userdata.borrow::<LNumberRange>() {
            self.out.push(TAG_NUMBER_RANGE);
            self.write_f32s(&[value.0.min, value.0.max]);
        } else if let Ok(value) = userdata.borrow::<LNumberSequence>() {
            self.out.push(TAG_NUMBER_SEQUENCE);
            self.write_length(value.0.keypoints.len())?;
            for keypoint in &value.0.keypoints {
                self.write_number_keypoint(keypoint);
            }
        } else if let Ok(value) = userdata.borrow::<LNumberSequenceKeypoint>() {
            self.out.push(TAG_NUMBER_SEQUENCE_KEYPOINT);
            self.write_number_keypoint(&value.0);
        } else if let Ok(value) = userdata.borrow::<LColorSequence>() {
            self.out.push(TAG_COLOR_SEQUENCE);
            self.write_length(value.0.keypoints.len())?;
            for keypoint in &value.0.keypoints {
                self.write_color_keypoint(keypoint);
            }
        } else if let Ok(value) = userdata.borrow::<LColorSequenceKeypoint>() {
            self.out.push(TAG_COLOR_SEQUENCE_KEYPOINT);
            self.write_color_keypoint(&value.0);
        } else if let Ok(value) = userdata.borrow::<LCFrame>() {
            let frame = rbx_types::CFrame::from(value.0);
            self.out.push(TAG_CFRAME);
            self.write_vector3(frame.position);
            let rotation = compact_rotation(frame.orientation);
            self.out.push(rotation.unwrap_or(0));
            if rotation.is_none() {
                self.write_vector3(frame.orientation.x);
                self.write_vector3(frame.orientation.y);
                self.write_vector3(frame.orientation.z);
            }
        } else if let Ok(value) = userdata.borrow::<LBrickColor>() {
            self.out.push(TAG_BRICK_COLOR);
            self.write_u32(value.0 as u32);
        } else if let Ok(value) = userdata.borrow::<LEnumItem>() {
            self.out.push(TAG_ENUM_ITEM);
            self.write_bytes(value.enum_name().as_bytes())?;
            self.write_u32(value.value);
        } else if let Ok(value) = userdata.borrow::<LRay>() {
            self.out.push(TAG_RAY);
            self.write_vector3(value.0.origin);
            self.write_vector3(value.0.direction);
        } else if let Ok(value) = userdata.borrow::<LRegion3>() {
            self.out.push(TAG_REGION3);
            self.write_vector3(value.0.min);
            self.write_vector3(value.0.max);
        } else if let Ok(value) = userdata.borrow::<LRegion3int16>() {
            self.out.push(TAG_REGION3INT16);
            self.write_vector3int16(value.0.min);
            self.write_vector3int16(value.0.max);
        } else if let Ok(value) = userdata.borrow::<LFaces>()
            && let Value::Faces(faces) = &value.0
        {
            self.out.push(TAG_FACES);
            self.write_u32(faces.bits().into());
        } else if let Ok(value) = userdata.borrow::<LAxes>()
            && let Value::Axes(axes) = &value.0
        {
            self.out.push(TAG_AXES);
            self.write_u32(axes.bits().into());
        } else if let Ok(value) = userdata.borrow::<LPhysicalProperties>()
            && let Value::PhysicalProperties(PhysicalProperties::Default) = &value.0
        {
            self.out.extend([TAG_PHYSICAL_PROPERTIES, 0]);
        } else if let Ok(value) = userdata.borrow::<LPhysicalProperties>()
            && let Value::PhysicalProperties(PhysicalProperties::Custom(properties)) = &value.0
        {
            self.out.extend([TAG_PHYSICAL_PROPERTIES, 1]);
            self.write_f32s(&[
                properties.density(),
                properties.friction(),
                properties.elasticity(),
                properties.friction_weight(),
                properties.elasticity_weight(),
                properties.acoustic_absorption(),
            ]);
        } else if let Ok(value) = userdata.borrow::<LFont>() {
            self.out.push(TAG_FONT);
            self.out.extend(value.0.weight.as_u16().to_le_bytes());
            self.out.push(value.0.style.as_u8());
            self.write_bytes(value.0.family.as_bytes())?;
            let face = value.0.cached_face_id.as_deref().unwrap_or_default();
            self.write_bytes(face.as_bytes())?;
        } else if let Ok(value) = userdata.borrow::<LCapabilities>() {
            self.out.push(TAG_SECURITY_CAPABILITIES);
            self.out.extend(value.0.bits().to_le_bytes());
        } else if let Ok(value) = userdata.borrow::<LPath2DControlPoint>() {
            self.out.push(TAG_PATH2D_CONTROL_POINT);
            self.write_udim2(value.position);
            self.write_udim2(value.left);
            self.write_udim2(value.right);
        } else if let Ok(value) = userdata.borrow::<LTweenInfo>() {
            self.out.push(TAG_TWEEN_INFO);
            self.write_f32s(&[value.time as f32, value.delay_time as f32]);
            self.out
                .extend(rook_types::int32(value.repeat_count as f64).to_le_bytes());
            self.write_u32(value.easing_style);
            self.write_u32(value.easing_direction);
            self.out.push(value.reverses.into());
        } else if userdata.type_id().is_none()
            || userdata.is::<LEnum>()
            || userdata.is::<LEnums>()
            || userdata.is::<LRotationCurveKey>()
        {
            self.out.push(TAG_NIL);
        } else {
            return Err(WRITING.error("value contains a type that cannot be serialized"));
        }
        Ok(())
    }

    fn number(&mut self, number: f64) {
        self.out.push(TAG_NUMBER);
        self.out.extend_from_slice(&number.to_le_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.out.extend(value.to_le_bytes());
    }

    fn write_length(&mut self, length: usize) -> Result<(), ScriptError> {
        let length = u32::try_from(length).map_err(|_| WRITING.error("value is too long"))?;
        self.write_u32(length);
        Ok(())
    }

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), ScriptError> {
        WRITING.charge_variable(&mut self.variable_bytes, bytes.len())?;
        self.write_length(bytes.len())?;
        self.out.extend_from_slice(bytes);
        Ok(())
    }

    fn write_f32s(&mut self, values: &[f32]) {
        self.out.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    }

    fn write_i16s(&mut self, values: &[i16]) {
        self.out.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    }

    fn write_vector3(&mut self, value: rbx_types::Vector3) {
        self.write_f32s(&[value.x, value.y, value.z]);
    }

    fn write_vector3int16(&mut self, value: rbx_types::Vector3int16) {
        self.write_i16s(&[value.x, value.y, value.z]);
    }

    fn write_udim(&mut self, value: rook_types::UDim) {
        self.write_f32s(&[value.scale]);
        self.out.extend(value.offset.to_le_bytes());
    }

    fn write_udim2(&mut self, value: rook_types::UDim2) {
        self.write_udim(value.x);
        self.write_udim(value.y);
    }

    fn write_number_keypoint(&mut self, keypoint: &NumberSequenceKeypoint) {
        self.write_f32s(&[keypoint.envelope, keypoint.time, keypoint.value]);
    }

    fn write_color_keypoint(&mut self, keypoint: &ColorSequenceKeypoint) {
        let color = keypoint.color;
        self.write_f32s(&[0.0, keypoint.time, color.r, color.g, color.b]);
    }

    fn charge_entry(&mut self) -> Result<(), ScriptError> {
        if self.entries >= MAX_TABLE_ENTRIES {
            return Err(WRITING.too_many_entries());
        }
        self.entries += 1;
        Ok(())
    }

    fn table(&mut self, table: &Table, depth: usize) -> Result<(), ScriptError> {
        let next = depth + 1;
        if next > MAX_DEPTH {
            return Err(WRITING.too_deep());
        }
        let address = table.to_pointer() as usize;
        if self.ancestors.contains(&address) {
            return Err(ScriptError("tables cannot be cyclic".into()));
        }
        self.ancestors.push(address);
        let result = self.table_contents(table, next);
        self.ancestors.pop();
        result
    }

    fn table_contents(&mut self, table: &Table, depth: usize) -> Result<(), ScriptError> {
        let first: LuaValue = table
            .raw_get(1)
            .map_err(|_| error("cannot read table contents"))?;
        if !first.is_nil() {
            self.out.push(TAG_ARRAY);
            let count_position = self.out.len();
            self.out.extend_from_slice(&0u32.to_le_bytes());
            let mut count = 0u32;
            for index in 1..=table.raw_len() {
                let value: LuaValue = table
                    .raw_get(index)
                    .map_err(|_| error("cannot read table contents"))?;
                self.charge_entry()?;
                self.value(&value, depth)?;
                count = count
                    .checked_add(1)
                    .ok_or_else(|| WRITING.too_many_entries())?;
            }
            self.out[count_position..count_position + 4].copy_from_slice(&count.to_le_bytes());
            return Ok(());
        }

        if table.is_empty() {
            self.out.push(TAG_ARRAY);
            self.out.extend_from_slice(&0u32.to_le_bytes());
            return Ok(());
        }
        self.out.push(TAG_DICTIONARY);
        let count_position = self.out.len();
        self.out.extend_from_slice(&0u32.to_le_bytes());
        let mut count = 0u32;
        for pair in table.clone().pairs::<LuaValue, LuaValue>() {
            let (key, value) = pair.map_err(|_| error("cannot read table contents"))?;
            self.charge_entry()?;
            self.write_bytes(&dictionary_key(self.lua, &key)?.as_bytes())?;
            self.value(&value, depth)?;
            count = count
                .checked_add(1)
                .ok_or_else(|| WRITING.too_many_entries())?;
        }
        self.out[count_position..count_position + 4].copy_from_slice(&count.to_le_bytes());
        Ok(())
    }
}

/// Decode one value from `bytes`, requiring the buffer to contain exactly
/// that value.
pub(super) fn decode(lua: &Lua, bytes: &[u8]) -> Result<LuaValue, ScriptError> {
    let mut decoder = Decoder {
        bytes,
        position: 0,
        entries: 0,
        variable_bytes: 0,
    };
    let value = decoder.value(lua, 0)?;
    if decoder.position != bytes.len() {
        return Err(READING.error("buffer has data after the serialized value"));
    }
    Ok(value)
}

struct Decoder<'a> {
    bytes: &'a [u8],
    position: usize,
    entries: usize,
    variable_bytes: usize,
}

impl<'a> Decoder<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], ScriptError> {
        let end = self
            .position
            .checked_add(length)
            .ok_or_else(end_of_buffer)?;
        let slice = self
            .bytes
            .get(self.position..end)
            .ok_or_else(end_of_buffer)?;
        self.position = end;
        Ok(slice)
    }

    fn array_of<const N: usize>(&mut self) -> Result<[u8; N], ScriptError> {
        self.take(N)?.try_into().map_err(|_| end_of_buffer())
    }

    fn u8(&mut self) -> Result<u8, ScriptError> {
        Ok(self.take(1)?[0])
    }

    fn i16(&mut self) -> Result<i16, ScriptError> {
        self.array_of().map(i16::from_le_bytes)
    }

    fn u32(&mut self) -> Result<u32, ScriptError> {
        self.array_of().map(u32::from_le_bytes)
    }

    fn f32(&mut self) -> Result<f32, ScriptError> {
        self.array_of().map(f32::from_le_bytes)
    }

    fn i32(&mut self) -> Result<i32, ScriptError> {
        self.array_of().map(i32::from_le_bytes)
    }

    fn bool(&mut self) -> Result<bool, ScriptError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(ScriptError("VariantSerializer bool is not 0 or 1".into())),
        }
    }

    fn bytes(&mut self) -> Result<&'a [u8], ScriptError> {
        let length = self.u32()? as usize;
        READING.charge_variable(&mut self.variable_bytes, length)?;
        self.take(length)
    }

    fn string_bytes(&mut self) -> Result<&'a [u8], ScriptError> {
        let length = self.u32()? as usize;
        if length > self.remaining() {
            return Err(length_past_end());
        }
        READING.charge_variable(&mut self.variable_bytes, length)?;
        self.take(length)
    }

    fn text(&mut self) -> Result<&'a str, ScriptError> {
        std::str::from_utf8(self.bytes()?).map_err(|_| error("invalid text"))
    }

    fn vector3int16(&mut self) -> Result<rbx_types::Vector3int16, ScriptError> {
        Ok(rbx_types::Vector3int16::new(
            self.i16()?,
            self.i16()?,
            self.i16()?,
        ))
    }

    fn udim2(&mut self) -> Result<rook_types::UDim2, ScriptError> {
        Ok(rook_types::UDim2 {
            x: self.udim()?,
            y: self.udim()?,
        })
    }

    fn number_keypoint(&mut self) -> Result<NumberSequenceKeypoint, ScriptError> {
        let (envelope, time, value) = (self.f32()?, self.f32()?, self.f32()?);
        Ok(NumberSequenceKeypoint::new(time, value, envelope))
    }

    fn color_keypoint(&mut self) -> Result<ColorSequenceKeypoint, ScriptError> {
        self.f32()?;
        let time = self.f32()?;
        let color = rbx_types::Color3::new(self.f32()?, self.f32()?, self.f32()?);
        Ok(ColorSequenceKeypoint::new(time, color))
    }

    fn keypoints<T>(
        &mut self,
        size: usize,
        read: impl Fn(&mut Self) -> Result<T, ScriptError>,
    ) -> Result<Vec<T>, ScriptError> {
        let count = self.u32()? as usize;
        if count > self.remaining() / size {
            return Err(end_of_buffer());
        }
        (0..count).map(|_| read(self)).collect()
    }

    fn number_keypoints(&mut self) -> Result<Vec<NumberSequenceKeypoint>, ScriptError> {
        let keypoints = self.keypoints(12, Self::number_keypoint)?;
        Ok(if keypoints.len() < 2 {
            vec![
                NumberSequenceKeypoint::new(0.0, 0.0, 0.0),
                NumberSequenceKeypoint::new(1.0, 0.0, 0.0),
            ]
        } else {
            keypoints
        })
    }

    fn easing(&mut self, lua: &Lua, enum_name: &str) -> Result<u32, ScriptError> {
        let value = self.u32()?;
        item_name(lua, &LuaValue::Number(value.into()), enum_name)
            .map(|_| value)
            .ok_or_else(|| error(format!("invalid EnumItem {enum_name} value {value}")))
    }

    fn vector3(&mut self) -> Result<rbx_types::Vector3, ScriptError> {
        Ok(rbx_types::Vector3::new(
            self.f32()?,
            self.f32()?,
            self.f32()?,
        ))
    }

    fn udim(&mut self) -> Result<rook_types::UDim, ScriptError> {
        let scale = self.f32()?;
        let offset = self.i32()?;
        Ok(rook_types::UDim::new(scale, offset))
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.position)
    }

    fn charge_entries(&self, count: usize) -> Result<(), ScriptError> {
        let remaining = MAX_TABLE_ENTRIES.saturating_sub(self.entries);
        if count > remaining {
            return Err(READING.too_many_entries());
        }
        Ok(())
    }

    fn value(&mut self, lua: &Lua, depth: usize) -> Result<LuaValue, ScriptError> {
        let tag = self.u8()?;
        match tag {
            TAG_NIL => Ok(LuaValue::Nil),
            TAG_BOOL => Ok(LuaValue::Boolean(self.bool()?)),
            TAG_NUMBER => Ok(LuaValue::Number(f64::from_le_bytes(self.array_of()?))),
            TAG_STRING => Ok(LuaValue::String(lua.create_string(self.string_bytes()?)?)),
            TAG_VECTOR3 => {
                let vector = self.vector3()?;
                Ok(LuaValue::Vector(mlua::Vector::new(
                    vector.x, vector.y, vector.z,
                )))
            }
            TAG_UDIM => Ok(LUDim(self.udim()?).into_lua(lua)?),
            TAG_UDIM2 => Ok(LUDim2(self.udim2()?).into_lua(lua)?),
            TAG_RAY => {
                let origin = self.vector3()?;
                let direction = self.vector3()?;
                Ok(LRay(rbx_types::Ray::new(origin, direction)).into_lua(lua)?)
            }
            TAG_BRICK_COLOR => {
                let number = self.u32()?;
                let color = u16::try_from(number)
                    .ok()
                    .and_then(rbx_types::BrickColor::from_number)
                    .unwrap_or(rbx_types::BrickColor::MediumStoneGrey);
                Ok(LBrickColor(color).into_lua(lua)?)
            }
            TAG_COLOR3 => {
                let r = self.f32()?;
                let g = self.f32()?;
                let b = self.f32()?;
                Ok(LColor3(rook_types::Color3::new(r, g, b)).into_lua(lua)?)
            }
            TAG_VECTOR2 => {
                let x = self.f32()?;
                let y = self.f32()?;
                Ok(LVector2(rook_types::Vector2::new(x, y)).into_lua(lua)?)
            }
            TAG_CFRAME => {
                let position = self.vector3()?;
                let rotation_id = self.u8()?;
                let orientation = if rotation_id == 0 {
                    let x = self.vector3()?;
                    let y = self.vector3()?;
                    let z = self.vector3()?;
                    rbx_types::Matrix3::new(x, y, z)
                } else {
                    rbx_types::Matrix3::from_basic_rotation_id(rotation_id).map_err(|_| {
                        ScriptError("VariantSerializer CFrame orientation is invalid".into())
                    })?
                };
                let frame = rook_types::CFrame::from(rbx_types::CFrame::new(position, orientation));
                Ok(LCFrame(frame).into_lua(lua)?)
            }
            TAG_ENUM_ITEM => {
                let name = self.text()?;
                let value = self.u32()?;
                let known = rook_reflection::database()
                    .enum_by_name(name)
                    .filter(|info| info.items.iter().any(|(_, held)| *held == value));
                Ok(match known {
                    Some(info) => push_item(lua, info.id, value)?,
                    None => LuaValue::Nil,
                })
            }
            TAG_NUMBER_RANGE => {
                let min = self.f32()?;
                let max = self.f32()?;
                Ok(LNumberRange(rbx_types::NumberRange::new(min, max)).into_lua(lua)?)
            }
            TAG_RECT => {
                let min = rbx_types::Vector2::new(self.f32()?, self.f32()?);
                let max = rbx_types::Vector2::new(self.f32()?, self.f32()?);
                Ok(LRect(rbx_types::Rect::new(min, max)).into_lua(lua)?)
            }
            TAG_BUFFER => Ok(LuaValue::Buffer(lua.create_buffer(self.bytes()?)?)),
            TAG_FACES => {
                let bits = self.u32()?;
                let faces = rbx_types::Faces::from_bits(bits as u8 & 0x3f)
                    .ok_or_else(|| error("invalid Faces"))?;
                Ok(opaque(lua, Value::Faces(faces))?)
            }
            TAG_AXES => {
                let bits = self.u32()?;
                let axes = rbx_types::Axes::from_bits(bits as u8 & 0x07)
                    .ok_or_else(|| error("invalid Axes"))?;
                Ok(opaque(lua, Value::Axes(axes))?)
            }
            TAG_VECTOR2INT16 => {
                let value = rbx_types::Vector2int16::new(self.i16()?, self.i16()?);
                Ok(LVector2int16(value).into_lua(lua)?)
            }
            TAG_VECTOR3INT16 => Ok(LVector3int16(self.vector3int16()?).into_lua(lua)?),
            TAG_NUMBER_SEQUENCE => {
                let keypoints = self.number_keypoints()?;
                Ok(LNumberSequence(NumberSequence { keypoints }).into_lua(lua)?)
            }
            TAG_NUMBER_SEQUENCE_KEYPOINT => {
                Ok(LNumberSequenceKeypoint(self.number_keypoint()?).into_lua(lua)?)
            }
            TAG_COLOR_SEQUENCE => {
                let keypoints = self.keypoints(20, Self::color_keypoint)?;
                if keypoints.len() < 2 {
                    return Err(error("a sequence needs at least two keypoints"));
                }
                Ok(LColorSequence(ColorSequence { keypoints }).into_lua(lua)?)
            }
            TAG_COLOR_SEQUENCE_KEYPOINT => {
                Ok(LColorSequenceKeypoint(self.color_keypoint()?).into_lua(lua)?)
            }
            TAG_PHYSICAL_PROPERTIES => {
                if !self.bool()? {
                    let value = Value::PhysicalProperties(PhysicalProperties::Default);
                    return Ok(Opaque::<PHYSICAL_PROPERTIES>(value).into_lua(lua)?);
                }
                let properties = rbx_types::CustomPhysicalProperties::new(
                    self.f32()?,
                    self.f32()?,
                    self.f32()?,
                    self.f32()?,
                    self.f32()?,
                    self.f32()?,
                );
                let value = Value::PhysicalProperties(PhysicalProperties::Custom(properties));
                Ok(opaque(lua, value)?)
            }
            TAG_REGION3 => {
                let region = rbx_types::Region3::new(self.vector3()?, self.vector3()?);
                Ok(LRegion3(region).into_lua(lua)?)
            }
            TAG_REGION3INT16 => {
                let region =
                    rbx_types::Region3int16::new(self.vector3int16()?, self.vector3int16()?);
                Ok(LRegion3int16(region).into_lua(lua)?)
            }
            TAG_FONT => {
                let weight = self.array_of().map(u16::from_le_bytes)?;
                let style = self.u8()?;
                let (Some(weight), Some(style)) = (
                    rook_types::FontWeight::from_u16(weight),
                    rook_types::FontStyle::from_u8(style),
                ) else {
                    return Err(ScriptError(
                        "VariantSerializer Font has an invalid weight or style".into(),
                    ));
                };
                let mut font = rook_types::Font::new(self.text()?, weight, style);
                let face = self.text()?;
                font.cached_face_id = (!face.is_empty()).then(|| face.to_owned());
                Ok(LFont(font).into_lua(lua)?)
            }
            TAG_SECURITY_CAPABILITIES => {
                let bits = self.array_of().map(u64::from_le_bytes)?;
                let value = rbx_types::SecurityCapabilities::from_bits(bits);
                Ok(LCapabilities(value).into_lua(lua)?)
            }
            TAG_PATH2D_CONTROL_POINT => Ok(LPath2DControlPoint {
                position: self.udim2()?,
                left: self.udim2()?,
                right: self.udim2()?,
            }
            .into_lua(lua)?),
            TAG_TWEEN_INFO => Ok(LTweenInfo {
                time: self.f32()?.into(),
                delay_time: self.f32()?.into(),
                repeat_count: self.i32()?.into(),
                easing_style: self.easing(lua, "EasingStyle")?,
                easing_direction: self.easing(lua, "EasingDirection")?,
                reverses: self.bool()?,
            }
            .into_lua(lua)?),
            TAG_ARRAY => self.array(lua, depth),
            TAG_DICTIONARY => self.dictionary(lua, depth),
            TAG_INSTANCE => Err(ScriptError(
                "VariantSerializer Instance values cannot be deserialized".into(),
            )),
            TAG_INSTANCE_REF => Err(ScriptError(
                "InstanceRef deserialization requires an ExpandedSerializer".into(),
            )),
            tag if UNREAD_TAGS.contains(&tag) => Err(if self.remaining() == 0 {
                end_of_buffer()
            } else {
                READING.error("buffer has data after the serialized value")
            }),
            _ => Err(ScriptError("Unknown serialization type".into())),
        }
    }

    fn array(&mut self, lua: &Lua, depth: usize) -> Result<LuaValue, ScriptError> {
        let next = depth + 1;
        if next > MAX_DEPTH {
            return Err(nested_too_deep());
        }
        let count = self.u32()? as usize;
        if count > self.remaining() {
            return Err(length_past_end());
        }
        self.charge_entries(count)?;
        let table = lua.create_table()?;
        for index in 1..=count {
            self.entries += 1;
            let value = self.value(lua, next)?;
            table.raw_set(index, value)?;
        }
        Ok(LuaValue::Table(table))
    }

    fn dictionary(&mut self, lua: &Lua, depth: usize) -> Result<LuaValue, ScriptError> {
        let next = depth + 1;
        if next > MAX_DEPTH {
            return Err(nested_too_deep());
        }
        let count = self.u32()? as usize;
        self.charge_entries(count)?;
        if count > self.remaining() / 5 {
            return Err(end_of_buffer());
        }
        let table = lua.create_table()?;
        for _ in 0..count {
            self.entries += 1;
            let key = lua.create_string(self.bytes()?)?;
            let value = self.value(lua, next)?;
            table.raw_set(key, value)?;
        }
        Ok(LuaValue::Table(table))
    }
}
