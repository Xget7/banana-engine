use mlua::{Buffer, Function, Lua, MultiValue, Table, Value as LuaValue, Vector};

use crate::runtime::ctx::args::number_of;
use crate::types::{err, located, wrong_argument};

pub(super) fn install(lua: &Lua) -> mlua::Result<()> {
    vector_buffers(lua)
}

fn integer(
    lua: &Lua,
    args: &MultiValue,
    at: usize,
    name: &str,
) -> mlua::Result<i64> {
    args.get(at)
        .and_then(number_of)
        .map(|n| n as i64)
        .ok_or_else(|| wrong_argument(lua, name, at + 1, "number", args.get(at)))
}

fn buffer_at(
    lua: &Lua,
    args: &MultiValue,
    name: &str,
    size: usize,
) -> mlua::Result<(Buffer, usize)> {
    let buffer = match args.get(0) {
        Some(LuaValue::Buffer(buffer)) => buffer.clone(),
        other => return Err(wrong_argument(lua, name, 1, "buffer", other)),
    };
    let offset = integer(lua, args, 1, name)?;
    usize::try_from(offset)
        .ok()
        .filter(|offset| buffer.len().checked_sub(size).is_some_and(|last| *offset <= last))
        .map(|offset| (buffer, offset))
        .ok_or_else(|| err(located(lua, "buffer access out of bounds")))
}

fn vector_buffers(lua: &Lua) -> mlua::Result<()> {
    let library: Table = lua.globals().get("buffer")?;
    for (read, write, width) in [
        ("readvectorf32x2", "writevectorf32x2", 2),
        ("readvectorf32x3", "writevectorf32x3", 3),
    ] {
        library.set(
            read,
            lua.create_function(move |lua, args: MultiValue| {
                let (buffer, offset) = buffer_at(lua, &args, read, width * 4)?;
                let mut parts = [0.0; 3];
                for (i, part) in parts.iter_mut().take(width).enumerate() {
                    *part = f32::from_le_bytes(buffer.read_bytes(offset + i * 4));
                }
                Ok(Vector::new(parts[0], parts[1], parts[2]))
            })?,
        )?;
        library.set(
            write,
            lua.create_function(move |lua, args: MultiValue| {
                let (buffer, offset) = buffer_at(lua, &args, write, width * 4)?;
                let vector = match args.get(2) {
                    Some(LuaValue::Vector(v)) => [v.x(), v.y(), v.z()],
                    other => return Err(wrong_argument(lua, write, 3, "vector", other)),
                };
                for (i, part) in vector.iter().take(width).enumerate() {
                    buffer.write_bytes(offset + i * 4, &part.to_le_bytes());
                }
                Ok(())
            })?,
        )?;
    }
    Ok(())
}
