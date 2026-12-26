#![allow(unsafe_code)]

use std::ffi::c_int;

use mlua::{Function, Lua, Table, ffi};

pub(super) fn install(lua: &Lua) -> mlua::Result<()> {
    let library: Table = lua.globals().get("string")?;
    let native: Function = library.get("format")?;
    let wrapped: Function = unsafe {
        lua.exec_raw(native, |state| {
            ffi::lua_pushcclosurek(state, format, c"format".as_ptr(), 1, None);
        })
    }?;
    library.set("format", wrapped)
}

unsafe extern "C-unwind" fn format(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        for at in 2..=ffi::lua_gettop(state) {
            if ffi::lua_type(state, at) != ffi::LUA_TNUMBER {
                continue;
            }
            let number = ffi::lua_tonumber(state, at);
            if number.is_nan() && number.is_sign_negative() {
                ffi::lua_pushnumber(state, f64::NAN);
                ffi::lua_replace(state, at);
            }
        }
        match ffi::lua_tocfunction(state, ffi::lua_upvalueindex(1)) {
            Some(native) => native(state),
            None => 0,
        }
    }
}
