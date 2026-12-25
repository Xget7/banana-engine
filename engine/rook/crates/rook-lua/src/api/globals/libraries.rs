use std::cell::Cell;

use mlua::thread::{ThreadEvent, ThreadTriggers};
use mlua::{Buffer, Function, Lua, MultiValue, Table, Value as LuaValue, Vector};

use unicode_segmentation::UnicodeSegmentation;

use crate::runtime::ctx::args::number_of;
use crate::runtime::ctx::errors::script_line;
use crate::types::{err, located, wrong_argument};

pub(super) fn install(lua: &Lua) -> mlua::Result<()> {
    vector_buffers(lua)?;
    graphemes(lua)?;
    super::string_format::install(lua)?;
    memory_categories(lua)
}

fn integer(lua: &Lua, args: &MultiValue, at: usize, name: &str) -> mlua::Result<i64> {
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
    let buffer = match args.front() {
        Some(LuaValue::Buffer(buffer)) => buffer.clone(),
        other => return Err(wrong_argument(lua, name, 1, "buffer", other)),
    };
    let offset = integer(lua, args, 1, name)?;
    usize::try_from(offset)
        .ok()
        .filter(|offset| {
            buffer
                .len()
                .checked_sub(size)
                .is_some_and(|last| *offset <= last)
        })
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

fn clusters(text: &[u8]) -> Vec<(usize, usize)> {
    let mut read = String::with_capacity(text.len());
    let mut origins = Vec::with_capacity(text.len() + 1);
    let mut at = 0;
    while let Some(chunk) = text[at..].utf8_chunks().next() {
        for c in chunk.valid().chars() {
            read.push(c);
            origins.extend(at..at + c.len_utf8());
            at += c.len_utf8();
        }
        if let Some(&lead) = chunk.invalid().first() {
            read.push(char::REPLACEMENT_CHARACTER);
            origins.extend([at; 3]);
            at += if (0xC2..=0xF4).contains(&lead) {
                (chunk.invalid().len() + 1).min(text.len() - at)
            } else {
                1
            };
        }
    }
    origins.push(at);
    read.grapheme_indices(true)
        .map(|(start, cluster)| (origins[start] + 1, origins[start + cluster.len()]))
        .collect()
}

fn position(value: i64, length: usize) -> Option<usize> {
    match value {
        0 => Some(1),
        1.. => usize::try_from(value).ok(),
        _ => usize::try_from(value + length as i64 + 1)
            .ok()
            .filter(|at| *at >= 1),
    }
}

fn graphemes(lua: &Lua) -> mlua::Result<()> {
    const NAME: &str = "graphemes";
    let library: Table = lua.globals().get("utf8")?;
    library.set(
        NAME,
        lua.create_function(|lua, args: MultiValue| -> mlua::Result<Function> {
            let text = match args.front() {
                Some(
                    value @ (LuaValue::String(_) | LuaValue::Integer(_) | LuaValue::Number(_)),
                ) => lua.coerce_string(value.clone())?,
                _ => None,
            };
            let Some(text) = text else {
                return Err(wrong_argument(lua, NAME, 1, "string", args.front()));
            };
            let bytes = text.as_bytes();
            let bound = |at: usize, default: i64| match args.get(at) {
                None | Some(LuaValue::Nil) => Ok(default),
                Some(_) => integer(lua, &args, at, NAME),
            };
            let from = position(bound(1, 1)?, bytes.len());
            let to = position(bound(2, -1)?, bytes.len());
            let kept: Vec<_> = match (from, to) {
                (Some(from), Some(to)) => clusters(&bytes)
                    .into_iter()
                    .filter(|&(start, end)| end >= from && start <= to)
                    .collect(),
                _ => Vec::new(),
            };
            let mut rest = kept.into_iter();
            lua.create_function_mut(move |_, _: MultiValue| {
                Ok(match rest.next() {
                    Some((start, end)) => MultiValue::from_iter([
                        LuaValue::Number(start as f64),
                        LuaValue::Number(end as f64),
                    ]),
                    None => MultiValue::new(),
                })
            })
        })?,
    )
}

fn script_name(lua: &Lua) -> String {
    script_line(lua)
        .and_then(|(path, _)| path.rsplit('.').next().map(str::to_owned))
        .unwrap_or_default()
}

fn memory_category(lua: &Lua, categories: &Table) -> mlua::Result<String> {
    match categories.raw_get::<Option<String>>(lua.current_thread())? {
        Some(category) => Ok(category),
        None => Ok(script_name(lua)),
    }
}

fn inherit_memory_categories(lua: &Lua, categories: Table) {
    lua.set_thread_event_callback(ThreadTriggers::ON_CREATE, move |lua, event| {
        if let ThreadEvent::Create(thread) = event
            && let Some(category) = categories.raw_get::<Option<String>>(lua.current_thread())?
        {
            categories.raw_set(thread, category)?;
        }
        Ok(())
    });
}

fn memory_categories(lua: &Lua) -> mlua::Result<()> {
    let debug: Table = lua.globals().get("debug")?;
    let categories = lua.create_table()?;
    let weak = lua.create_table()?;
    weak.raw_set("__mode", "k")?;
    categories.set_metatable(Some(weak))?;
    let of = categories.clone();
    debug.set(
        "getmemorycategory",
        lua.create_function(move |lua, _: MultiValue| memory_category(lua, &of))?,
    )?;
    let of = categories.clone();
    let inherited = Cell::new(false);
    debug.set(
        "setmemorycategory",
        lua.create_function(move |lua, category: String| {
            if !inherited.replace(true) {
                inherit_memory_categories(lua, of.clone());
            }
            let before = memory_category(lua, &of)?;
            of.raw_set(lua.current_thread(), category)?;
            Ok(before)
        })?,
    )?;
    debug.set(
        "resetmemorycategory",
        lua.create_function(move |lua, _: MultiValue| {
            categories.raw_set(lua.current_thread(), LuaValue::Nil)
        })?,
    )?;
    debug.set(
        "dumpcodesize",
        lua.create_function(|_, _: MultiValue| {
            Err::<(), _>(err("dumpcodesize can only be called from CommandBar"))
        })?,
    )
}
