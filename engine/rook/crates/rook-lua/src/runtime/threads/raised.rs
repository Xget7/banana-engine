#![allow(unsafe_code)]

use std::ffi::c_int;

use mlua::{Function, Lua, Table, Value as LuaValue, ffi};

use crate::runtime::ctx::args::{display_value, type_name};

const NOTE: &std::ffi::CStr = c"rook.note_raised_table";
const MAX_DEPTH: usize = 16;
const MAX_BYTES: usize = 16 * 1024;
const CYCLE: &str = "*** cycle table reference detected ***";

struct Raised(Table);

pub(crate) fn error_function(lua: &Lua) -> mlua::Result<Function> {
    let note = lua.create_function(|lua, table: Table| {
        lua.set_app_data(Raised(table));
        Ok(())
    })?;
    lua.set_named_registry_value("rook.note_raised_table", note)?;
    unsafe {
        lua.exec_raw((), |state| {
            ffi::lua_pushcclosurek(state, raise, c"error".as_ptr(), 0, None);
        })
    }
}

unsafe extern "C-unwind" fn raise(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        let level = ffi::luaL_optinteger_(state, 2, 1);
        ffi::lua_settop(state, 1);
        if ffi::lua_type(state, 1) == ffi::LUA_TTABLE {
            ffi::lua_getfield(state, ffi::LUA_REGISTRYINDEX, NOTE.as_ptr());
            ffi::lua_pushvalue(state, 1);
            ffi::lua_call(state, 1, 0);
        } else if ffi::lua_isstring(state, 1) != 0 && level > 0 {
            ffi::luaL_where(state, level);
            ffi::lua_pushvalue(state, 1);
            ffi::lua_concat(state, 2);
        }
        ffi::lua_error(state)
    }
}

pub(crate) fn forget(lua: &Lua) {
    drop(lua.remove_app_data::<Raised>());
}

pub(crate) fn take(lua: &Lua, message: &str) -> Option<Table> {
    let Raised(table) = lua.remove_app_data::<Raised>()?;
    (message == format!("table: {:?}", table.to_pointer())).then_some(table)
}

pub(crate) fn describe(lua: &Lua, table: &Table) -> String {
    let mut text = String::new();
    write_table(lua, table, &mut Vec::new(), &mut text);
    text
}

fn write_table(lua: &Lua, table: &Table, open: &mut Vec<usize>, text: &mut String) {
    let pointer = table.to_pointer() as usize;
    if open.contains(&pointer) {
        text.push_str(CYCLE);
        return;
    }
    if open.len() == MAX_DEPTH {
        text.push_str("...");
        return;
    }
    open.push(pointer);
    text.push('{');
    let mut first = true;
    for (key, value) in table.pairs::<LuaValue, LuaValue>().flatten() {
        if !std::mem::take(&mut first) {
            text.push_str(", ");
        }
        if text.len() >= MAX_BYTES {
            text.push_str("...");
            break;
        }
        text.push('[');
        if let LuaValue::String(key) = &key {
            text.push('"');
            push_cut(text, &key.to_string_lossy());
            text.push('"');
        } else {
            write_value(lua, &key, open, text);
        }
        text.push_str("] = ");
        write_value(lua, &value, open, text);
    }
    text.push('}');
    open.pop();
}

fn write_value(lua: &Lua, value: &LuaValue, open: &mut Vec<usize>, text: &mut String) {
    match value {
        LuaValue::Table(table) => write_table(lua, table, open, text),
        LuaValue::UserData(_) if type_name(value) == "userdata" => text.push_str("userdata"),
        value => push_cut(text, &display_value(lua, value)),
    }
}

fn push_cut(text: &mut String, part: &str) {
    let room = MAX_BYTES.saturating_sub(text.len());
    if part.len() <= room {
        text.push_str(part);
        return;
    }
    text.push_str(&part[..part.floor_char_boundary(room)]);
    text.push_str("...");
}
