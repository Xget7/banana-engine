#![allow(unsafe_code)]

use std::ffi::c_int;

use mlua::{Function, Lua, ffi};

pub(super) fn method_name(lua: &Lua) -> mlua::Result<Function> {
    unsafe {
        lua.exec_raw((), |state| {
            ffi::lua_pushcclosurek(state, name, c"method_name".as_ptr(), 0, None);
        })
    }
}

unsafe extern "C-unwind" fn name(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        let name = ffi::lua_namecallatom(state, std::ptr::null_mut());
        if name.is_null() {
            ffi::lua_pushnil(state);
        } else {
            ffi::lua_pushstring(state, name);
        }
        1
    }
}
