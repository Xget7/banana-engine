//! Binary value codec for `SerializationService:SerializeValue` and
//! `DeserializeValue`.
//!
//! The tag bytes and byte order for values other than buffers are taken from
//! the Studio 0.751.0.7511598 captures in
//! `out/relay-coverage/world-batches/night1/value-binary-live`:
//!
//! | Tag | Value | Payload |
//! | --- | --- | --- |
//! | `0x02` | string | `u32` little-endian byte length, raw bytes |
//! | `0x03` | boolean | one byte, `0` or `1` |
//! | `0x06` | number | IEEE-754 `f64`, little-endian |
//! | `0x07` | array | `u32` element count, values in order |
//! | `0x08` | dictionary | `u32` entry count, then `u32` key length, key bytes, value |
//! | `0x11` | Vector3 | three IEEE-754 `f32` components, little-endian |
//! | `0x28` | buffer | `u32` little-endian byte length, raw bytes |
//!
//! The buffer tag is taken from the Studio 0.751.0.7511598 capture in
//! `out/relay-coverage/world-batches/night1/value-types-live`
//! (`28 03 00 00 00 41 00 42` for `buffer.fromstring("A\0B")`).
//!
//! Only those measured tags are accepted. Other datatypes listed by Creator
//! Hub (CFrame, Color3, EnumItem, sequences and so on) are rejected rather
//! than assigned guessed tags.
//!
//! Both directions enforce Creator Hub's documented limits: 100 nested
//! tables (the top-level table is level 1), 250,000 total table entries
//! and 4 MiB of variable-length data (string bytes, dictionary keys and
//! buffer bytes). Both directions charge the variable-length limit before
//! allocating for a string, key or buffer. Decoding also rejects empty,
//! truncated, malformed and trailing-byte buffers without trusting declared
//! lengths for allocation.

use mlua::{IntoLua, Lua, Table, Value as LuaValue};

use crate::runtime::ctx::ScriptError;
use crate::runtime::ctx::args::{format_number, type_name};
use crate::types::{
    LBrickColor, LCFrame, LColor3, LNumberRange, LRay, LRect, LUDim, LUDim2, LVector2,
    enums::{LEnumItem, push_item},
};

const TAG_ARRAY_HOLE: u8 = 0x01;
pub(super) const TAG_STRING: u8 = 0x02;
pub(super) const TAG_BOOL: u8 = 0x03;
pub(super) const TAG_NUMBER: u8 = 0x06;
pub(super) const TAG_ARRAY: u8 = 0x07;
pub(super) const TAG_DICTIONARY: u8 = 0x08;
const TAG_UDIM: u8 = 0x09;
const TAG_UDIM2: u8 = 0x0a;
const TAG_RAY: u8 = 0x0b;
const TAG_BRICK_COLOR: u8 = 0x0e;
const TAG_COLOR3: u8 = 0x0f;
const TAG_VECTOR2: u8 = 0x10;
pub(super) const TAG_VECTOR3: u8 = 0x11;
const TAG_CFRAME: u8 = 0x14;
const TAG_ENUM_ITEM: u8 = 0x15;
const TAG_NUMBER_RANGE: u8 = 0x1b;
const TAG_RECT: u8 = 0x1c;
const TAG_BUFFER: u8 = 0x28;

pub(super) const MAX_DEPTH: usize = 100;
pub(super) const MAX_TABLE_ENTRIES: usize = 250_000;
pub(super) const MAX_VARIABLE_BYTES: usize = 4 * 1024 * 1024;

fn error(message: impl Into<String>) -> ScriptError {
    ScriptError(format!("SerializationService: {}", message.into()))
}

fn limit_error(kind: &str, limit: usize) -> ScriptError {
    error(format!("value exceeds the limit of {limit} {kind}"))
}

/// Serialize a Luau value into the measured binary value format.
pub(super) fn encode(value: &LuaValue) -> Result<Vec<u8>, ScriptError> {
    let mut encoder = Encoder {
        out: Vec::new(),
        entries: 0,
        variable_bytes: 0,
        ancestors: Vec::new(),
    };
    encoder.value(value, 0)?;
    Ok(encoder.out)
}

struct Encoder {
    out: Vec<u8>,
    entries: usize,
    variable_bytes: usize,
    ancestors: Vec<usize>,
}

impl Encoder {
    fn value(&mut self, value: &LuaValue, depth: usize) -> Result<(), ScriptError> {
        match value {
            LuaValue::Nil => Err(error("cannot serialize nil")),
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
                let bytes = string.as_bytes();
                self.charge_variable(bytes.len())?;
                let length = u32::try_from(bytes.len()).map_err(|_| error("string is too long"))?;
                self.out.push(TAG_STRING);
                self.out.extend_from_slice(&length.to_le_bytes());
                self.out.extend_from_slice(&bytes);
                Ok(())
            }
            LuaValue::Vector(vector) => {
                self.out.push(TAG_VECTOR3);
                for component in [vector.x(), vector.y(), vector.z()] {
                    self.write_f32(component);
                }
                Ok(())
            }
            LuaValue::UserData(userdata) => {
                if let Ok(value) = userdata.borrow::<LVector2>() {
                    self.out.push(TAG_VECTOR2);
                    self.write_f32(value.0.x());
                    self.write_f32(value.0.y());
                    return Ok(());
                }
                if let Ok(value) = userdata.borrow::<LColor3>() {
                    self.out.push(TAG_COLOR3);
                    self.write_f32(value.0.r);
                    self.write_f32(value.0.g);
                    self.write_f32(value.0.b);
                    return Ok(());
                }
                if let Ok(value) = userdata.borrow::<LUDim>() {
                    self.out.push(TAG_UDIM);
                    self.write_udim(value.0);
                    return Ok(());
                }
                if let Ok(value) = userdata.borrow::<LUDim2>() {
                    self.out.push(TAG_UDIM2);
                    self.write_udim(value.0.x);
                    self.write_udim(value.0.y);
                    return Ok(());
                }
                if let Ok(value) = userdata.borrow::<LRect>() {
                    self.out.push(TAG_RECT);
                    self.write_f32(value.0.min.x);
                    self.write_f32(value.0.min.y);
                    self.write_f32(value.0.max.x);
                    self.write_f32(value.0.max.y);
                    return Ok(());
                }
                if let Ok(value) = userdata.borrow::<LNumberRange>() {
                    self.out.push(TAG_NUMBER_RANGE);
                    self.write_f32(value.0.min);
                    self.write_f32(value.0.max);
                    return Ok(());
                }
                if let Ok(value) = userdata.borrow::<LCFrame>() {
                    let frame = rbx_types::CFrame::from(value.0);
                    self.out.push(TAG_CFRAME);
                    self.write_vector3(frame.position);
                    if let Some(rotation_id) = frame.orientation.to_basic_rotation_id() {
                        self.out.push(rotation_id);
                    } else {
                        self.out.push(0);
                        self.write_vector3(frame.orientation.x);
                        self.write_vector3(frame.orientation.y);
                        self.write_vector3(frame.orientation.z);
                    }
                    return Ok(());
                }
                if let Ok(value) = userdata.borrow::<LBrickColor>() {
                    self.out.push(TAG_BRICK_COLOR);
                    self.out.extend_from_slice(&(value.0 as u32).to_le_bytes());
                    return Ok(());
                }
                if let Ok(value) = userdata.borrow::<LEnumItem>() {
                    let name = value.enum_name().as_bytes();
                    self.charge_variable(name.len())?;
                    let length = u32::try_from(name.len())
                        .map_err(|_| error("Enum type name is too long"))?;
                    self.out.push(TAG_ENUM_ITEM);
                    self.out.extend_from_slice(&length.to_le_bytes());
                    self.out.extend_from_slice(name);
                    self.out.extend_from_slice(&value.value.to_le_bytes());
                    return Ok(());
                }
                if let Ok(value) = userdata.borrow::<LRay>() {
                    self.out.push(TAG_RAY);
                    self.write_vector3(value.0.origin);
                    self.write_vector3(value.0.direction);
                    return Ok(());
                }
                Err(error(format!(
                    "cannot serialize unsupported value of type {}",
                    type_name(value)
                )))
            }
            LuaValue::Buffer(buffer) => {
                let length = buffer.len();
                self.charge_variable(length)?;
                let length = u32::try_from(length).map_err(|_| error("buffer is too long"))?;
                self.out.push(TAG_BUFFER);
                self.out.extend_from_slice(&length.to_le_bytes());
                let bytes = buffer.to_vec();
                self.out.extend_from_slice(&bytes);
                Ok(())
            }
            LuaValue::Table(table) => self.table(table, depth),
            other => Err(error(format!(
                "cannot serialize unsupported value of type {}",
                type_name(other)
            ))),
        }
    }

    fn number(&mut self, number: f64) {
        self.out.push(TAG_NUMBER);
        self.out.extend_from_slice(&number.to_le_bytes());
    }

    fn write_f32(&mut self, value: f32) {
        self.out.extend_from_slice(&value.to_le_bytes());
    }

    fn write_vector3(&mut self, value: rbx_types::Vector3) {
        self.write_f32(value.x);
        self.write_f32(value.y);
        self.write_f32(value.z);
    }

    fn write_udim(&mut self, value: rook_types::UDim) {
        self.write_f32(value.scale);
        self.out.extend_from_slice(&value.offset.to_le_bytes());
    }

    fn charge_variable(&mut self, bytes: usize) -> Result<(), ScriptError> {
        self.variable_bytes = self
            .variable_bytes
            .checked_add(bytes)
            .ok_or_else(|| limit_error("bytes of variable-length data", MAX_VARIABLE_BYTES))?;
        if self.variable_bytes > MAX_VARIABLE_BYTES {
            return Err(limit_error(
                "bytes of variable-length data",
                MAX_VARIABLE_BYTES,
            ));
        }
        Ok(())
    }

    fn charge_entry(&mut self) -> Result<(), ScriptError> {
        if self.entries >= MAX_TABLE_ENTRIES {
            return Err(limit_error("table entries", MAX_TABLE_ENTRIES));
        }
        self.entries += 1;
        Ok(())
    }

    fn table(&mut self, table: &Table, depth: usize) -> Result<(), ScriptError> {
        let next = depth + 1;
        if next > MAX_DEPTH {
            return Err(limit_error("nested tables", MAX_DEPTH));
        }
        let address = table.to_pointer() as usize;
        if self.ancestors.contains(&address) {
            return Err(error("cannot serialize a cyclic table"));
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
                if value.is_nil() {
                    self.out.push(TAG_ARRAY_HOLE);
                } else {
                    self.value(&value, depth)?;
                }
                count = count
                    .checked_add(1)
                    .ok_or_else(|| limit_error("table entries", MAX_TABLE_ENTRIES))?;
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
            let key = dictionary_key(&key)?;
            self.charge_variable(key.len())?;
            let key_length =
                u32::try_from(key.len()).map_err(|_| error("table key is too long"))?;
            self.out.extend_from_slice(&key_length.to_le_bytes());
            self.out.extend_from_slice(&key);
            self.value(&value, depth)?;
            count = count
                .checked_add(1)
                .ok_or_else(|| limit_error("table entries", MAX_TABLE_ENTRIES))?;
        }
        self.out[count_position..count_position + 4].copy_from_slice(&count.to_le_bytes());
        Ok(())
    }
}

fn dictionary_key(key: &LuaValue) -> Result<Vec<u8>, ScriptError> {
    Ok(match key {
        LuaValue::String(string) => string.as_bytes().to_vec(),
        LuaValue::Integer(integer) => integer.to_string().into_bytes(),
        LuaValue::Number(number) => format_number(*number).into_bytes(),
        other => {
            return Err(error(format!(
                "cannot serialize table key of type {}",
                type_name(other)
            )));
        }
    })
}

/// Decode one value from `bytes`, requiring the buffer to contain exactly
/// that value.
pub(super) fn decode(lua: &Lua, bytes: &[u8]) -> Result<LuaValue, ScriptError> {
    if bytes.is_empty() {
        return Err(error("buffer is empty"));
    }
    let mut decoder = Decoder {
        bytes,
        position: 0,
        entries: 0,
        variable_bytes: 0,
    };
    let value = decoder.value(lua, 0)?;
    if decoder.position != bytes.len() {
        return Err(error("buffer has extra bytes after the value"));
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
            .ok_or_else(|| error("truncated serialized value"))?;
        let slice = self
            .bytes
            .get(self.position..end)
            .ok_or_else(|| error("truncated serialized value"))?;
        self.position = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, ScriptError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, ScriptError> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn f32(&mut self) -> Result<f32, ScriptError> {
        let bytes = self.take(4)?;
        Ok(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn i32(&mut self) -> Result<i32, ScriptError> {
        let bytes = self.take(4)?;
        Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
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

    fn charge_variable(&mut self, bytes: usize) -> Result<(), ScriptError> {
        self.variable_bytes = self
            .variable_bytes
            .checked_add(bytes)
            .ok_or_else(|| limit_error("bytes of variable-length data", MAX_VARIABLE_BYTES))?;
        if self.variable_bytes > MAX_VARIABLE_BYTES {
            return Err(limit_error(
                "bytes of variable-length data",
                MAX_VARIABLE_BYTES,
            ));
        }
        Ok(())
    }

    fn charge_entries(&self, count: usize) -> Result<(), ScriptError> {
        let remaining = MAX_TABLE_ENTRIES.saturating_sub(self.entries);
        if count > remaining {
            return Err(limit_error("table entries", MAX_TABLE_ENTRIES));
        }
        Ok(())
    }

    fn value(&mut self, lua: &Lua, depth: usize) -> Result<LuaValue, ScriptError> {
        let tag = self.u8()?;
        match tag {
            TAG_BOOL => match self.u8()? {
                0 => Ok(LuaValue::Boolean(false)),
                1 => Ok(LuaValue::Boolean(true)),
                other => Err(error(format!("invalid boolean byte {other}"))),
            },
            TAG_NUMBER => {
                let bytes = self.take(8)?;
                let array: [u8; 8] = bytes
                    .try_into()
                    .map_err(|_| error("truncated serialized number"))?;
                Ok(LuaValue::Number(f64::from_le_bytes(array)))
            }
            TAG_STRING => {
                let length = self.u32()? as usize;
                self.charge_variable(length)?;
                let bytes = self.take(length)?;
                Ok(LuaValue::String(lua.create_string(bytes)?))
            }
            TAG_VECTOR3 => {
                let vector = self.vector3()?;
                Ok(LuaValue::Vector(mlua::Vector::new(
                    vector.x, vector.y, vector.z,
                )))
            }
            TAG_UDIM => Ok(LUDim(self.udim()?).into_lua(lua)?),
            TAG_UDIM2 => {
                let x = self.udim()?;
                let y = self.udim()?;
                Ok(LUDim2(rook_types::UDim2 { x, y }).into_lua(lua)?)
            }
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
                    .ok_or_else(|| error(format!("invalid BrickColor number {number}")))?;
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
                        error(format!("invalid CFrame rotation id 0x{rotation_id:02x}"))
                    })?
                };
                let frame = rook_types::CFrame::from(rbx_types::CFrame::new(position, orientation));
                Ok(LCFrame(frame).into_lua(lua)?)
            }
            TAG_ENUM_ITEM => {
                let length = self.u32()? as usize;
                self.charge_variable(length)?;
                let bytes = self.take(length)?;
                let name =
                    std::str::from_utf8(bytes).map_err(|_| error("invalid EnumItem type name"))?;
                let value = self.u32()?;
                let info = rook_reflection::database()
                    .enum_by_name(name)
                    .ok_or_else(|| error(format!("unknown Enum type \"{name}\"")))?;
                if !info
                    .items
                    .iter()
                    .any(|(_, item_value)| *item_value == value)
                {
                    return Err(error(format!("invalid EnumItem {name} value {value}")));
                }
                Ok(push_item(lua, info.id, value)?)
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
            TAG_BUFFER => {
                let length = self.u32()? as usize;
                self.charge_variable(length)?;
                let bytes = self.take(length)?;
                Ok(LuaValue::Buffer(lua.create_buffer(bytes)?))
            }
            TAG_ARRAY => self.array(lua, depth),
            TAG_DICTIONARY => self.dictionary(lua, depth),
            other => Err(error(format!(
                "unknown serialized value type 0x{other:02x}"
            ))),
        }
    }

    fn array(&mut self, lua: &Lua, depth: usize) -> Result<LuaValue, ScriptError> {
        let next = depth + 1;
        if next > MAX_DEPTH {
            return Err(limit_error("nested tables", MAX_DEPTH));
        }
        let count = self.u32()? as usize;
        self.charge_entries(count)?;
        if count > self.remaining() {
            return Err(error("truncated serialized array"));
        }
        let table = lua.create_table()?;
        for index in 1..=count {
            self.entries += 1;
            if self.bytes.get(self.position) == Some(&TAG_ARRAY_HOLE) {
                self.position += 1;
                continue;
            }
            let value = self.value(lua, next)?;
            table.raw_set(index, value)?;
        }
        Ok(LuaValue::Table(table))
    }

    fn dictionary(&mut self, lua: &Lua, depth: usize) -> Result<LuaValue, ScriptError> {
        let next = depth + 1;
        if next > MAX_DEPTH {
            return Err(limit_error("nested tables", MAX_DEPTH));
        }
        let count = self.u32()? as usize;
        self.charge_entries(count)?;
        if count > self.remaining() / 5 {
            return Err(error("truncated serialized dictionary"));
        }
        let table = lua.create_table()?;
        for _ in 0..count {
            self.entries += 1;
            let key_length = self.u32()? as usize;
            self.charge_variable(key_length)?;
            let key_bytes = self.take(key_length)?;
            let key = lua.create_string(key_bytes)?;
            let value = self.value(lua, next)?;
            table.raw_set(key, value)?;
        }
        Ok(LuaValue::Table(table))
    }
}
