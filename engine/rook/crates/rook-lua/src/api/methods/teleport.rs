//! TeleportService and TeleportOptions. Rook runs one place and nobody
//! arrives in it by teleport, so what a player arrived with is always
//! nothing. A TeleportOptions instance only keeps the data a script gives
//! it, and reads it back; TeleportService keeps its settings and the loading
//! GUI set for a next teleport per DataModel. Nothing here teleports or
//! contacts Roblox.

use std::ffi::c_void;

use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;

use crate::api::instance::key_of;
use crate::api::methods::{RawMethod, nil};
use crate::runtime::ctx::args::{Args, type_name};
use crate::runtime::ctx::convert::datatype_value;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, lua_error_message};
use crate::types::enums::LEnumItem;

/// Where each TeleportOptions instance's data lives, by instance key, so a
/// value belongs to the instance and not to the userdata it was set through.
const OPTIONS: &str = "rook.teleport_options";

/// The teleport settings kept by this DataModel, by string key
/// (TeleportService:GetTeleportSetting and SetTeleportSetting).
const SETTINGS: &str = "rook.teleport_settings";

/// The loading GUI this DataModel's client set for its next teleport
/// (TeleportService:SetTeleportGui), keyed by instance.
const PENDING_GUI: &str = "rook.teleport_pending_gui";

fn named_table(lua: &Lua, name: &str) -> mlua::Result<Table> {
    match lua.named_registry_value::<Option<Table>>(name)? {
        Some(t) => Ok(t),
        None => {
            let t = lua.create_table()?;
            lua.set_named_registry_value(name, t.clone())?;
            Ok(t)
        }
    }
}

fn options_table(lua: &Lua) -> mlua::Result<Table> {
    named_table(lua, OPTIONS)
}

fn settings_table(lua: &Lua) -> mlua::Result<Table> {
    named_table(lua, SETTINGS)
}

/// Drop what `id` kept, as it's being freed.
pub(crate) fn forget(lua: &Lua, id: InstanceId) -> mlua::Result<()> {
    if let Some(all) = lua.named_registry_value::<Option<Table>>(OPTIONS)? {
        all.raw_set(key_of(id), LuaValue::Nil)?;
    }
    if let Some(pending) = lua.named_registry_value::<Option<Table>>(PENDING_GUI)? {
        pending.raw_set(key_of(id), LuaValue::Nil)?;
    }
    Ok(())
}

fn cast(e: &mlua::Error) -> ScriptError {
    ScriptError(lua_error_message(e))
}

/// GetTeleportData returns the value SetTeleportData stored, nil when none
/// was set (creator-docs TeleportOptions).
fn get_teleport_data(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let all = options_table(lua).map_err(|e| cast(&e))?;
    let stored: LuaValue = all.raw_get(key_of(this)).map_err(|e| cast(&e))?;
    let copy = teleport_value(lua, &stored, &mut CopyBudget::default())?;
    Outcome::ret(lua, copy)
}

/// SetTeleportData keeps a copy of the value, so later changes to the
/// table a script passed don't reach it. Data crossing a teleport is
/// serialized, and what GetTeleportData hands back is copied too, so one
/// instance's data can't be reached from another.
fn set_teleport_data(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let copy = teleport_value(lua, a.get(0), &mut CopyBudget::default())?;
    let all = options_table(lua).map_err(|e| cast(&e))?;
    all.raw_set(key_of(this), copy).map_err(|e| cast(&e))?;
    Outcome::ret(lua, ())
}

/// GetTeleportSetting returns nil for a key nothing stored, and a fresh
/// copy of the value for one that was, so a caller can't change the copy
/// the next call hands out (creator-docs TeleportService:GetTeleportSetting).
fn get_teleport_setting(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let setting = a.string(0)?;
    let all = settings_table(lua).map_err(|e| cast(&e))?;
    let stored: LuaValue = all.raw_get(setting).map_err(|e| cast(&e))?;
    let copy = teleport_value(lua, &stored, &mut CopyBudget::default())?;
    Outcome::ret(lua, copy)
}

/// SetTeleportSetting keeps a copy under the key, replacing an earlier
/// value; nil clears it (creator-docs TeleportService:SetTeleportSetting).
/// The value rules are the ones teleport data crosses with.
fn set_teleport_setting(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let setting = a.string(0)?;
    let copy = teleport_value(lua, a.get(1), &mut CopyBudget::default())?;
    let all = settings_table(lua).map_err(|e| cast(&e))?;
    all.raw_set(setting, copy).map_err(|e| cast(&e))?;
    Outcome::ret(lua, ())
}

/// SetTeleportGui keeps the loading GUI for the next teleport, replacing
/// the one set before (creator-docs TeleportService:SetTeleportGui). It
/// neither reparents the GUI nor makes it an arriving one: no teleport
/// happens in Rook, so GetArrivingTeleportGui stays nil.
fn set_teleport_gui(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let gui = a.instance(0)?;
    let pending = lua.create_table().map_err(|e| cast(&e))?;
    pending.raw_set(key_of(gui), true).map_err(|e| cast(&e))?;
    lua.set_named_registry_value(PENDING_GUI, pending)
        .map_err(|e| cast(&e))?;
    Outcome::ret(lua, ())
}

pub(crate) fn copy_value(lua: &Lua, value: &LuaValue) -> ApiResult<LuaValue> {
    teleport_value(lua, value, &mut CopyBudget::default())
}

// Local runtime limits. Creator Hub specifies reasonable depth and size
// without numeric thresholds. Count repeated subtrees on every expansion.
#[derive(Default)]
struct CopyBudget {
    ancestors: Vec<*const c_void>,
    entries: usize,
    bytes: usize,
}

/// What teleport data may hold (creator-docs TeleportOptions:SetTeleportData,
/// "Allowed data types"): primitives, value types, Enum items, and tables
/// without mixed keys holding only those. Instances and other engine state,
/// functions and threads can't cross a server boundary.
fn teleport_value(lua: &Lua, value: &LuaValue, within: &mut CopyBudget) -> ApiResult<LuaValue> {
    Ok(match value {
        LuaValue::Nil
        | LuaValue::Boolean(_)
        | LuaValue::Integer(_)
        | LuaValue::Number(_)
        | LuaValue::String(_) => value.clone(),
        LuaValue::Buffer(buffer) => {
            within.bytes = within.bytes.saturating_add(buffer.len());
            if within.bytes > 1024 * 1024 {
                return Err(ScriptError("Teleport data buffer limit exceeded".into()));
            }
            LuaValue::Buffer(lua.create_buffer(buffer.to_vec()).map_err(|e| cast(&e))?)
        }
        LuaValue::Vector(vector) => LuaValue::Vector(*vector),
        LuaValue::UserData(ud) => {
            if ud.is::<LEnumItem>() || datatype_value(ud).is_some() {
                value.clone()
            } else {
                return Err(unsupported(value));
            }
        }
        LuaValue::Table(table) => LuaValue::Table(teleport_table(lua, table, within)?),
        _ => return Err(unsupported(value)),
    })
}

fn unsupported(value: &LuaValue) -> ScriptError {
    ScriptError(format!("Teleport data cannot contain {}", type_name(value)))
}

fn teleport_table(lua: &Lua, table: &Table, within: &mut CopyBudget) -> ApiResult<Table> {
    let address = table.to_pointer();
    if within.ancestors.contains(&address) {
        return Err(ScriptError("Teleport data cannot contain itself".into()));
    }
    if within.ancestors.len() >= 64 {
        return Err(ScriptError("Teleport data nesting limit exceeded".into()));
    }
    within.ancestors.push(address);
    let copy = lua.create_table().map_err(|e| cast(&e))?;
    let (mut array, mut dictionary) = (false, false);
    for pair in table.clone().pairs::<LuaValue, LuaValue>() {
        within.entries += 1;
        if within.entries > 65_536 {
            return Err(ScriptError("Teleport data entry limit exceeded".into()));
        }
        let (key, value) = pair.map_err(|e| cast(&e))?;
        match &key {
            LuaValue::Integer(_) | LuaValue::Number(_) => array = true,
            _ => dictionary = true,
        }
        let key = teleport_value(lua, &key, within)?;
        let value = teleport_value(lua, &value, within)?;
        copy.raw_set(key, value).map_err(|e| cast(&e))?;
    }
    within.ancestors.pop();
    if array && dictionary {
        return Err(ScriptError(
            "Teleport data tables cannot mix array and dictionary keys".into(),
        ));
    }
    Ok(copy)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("TeleportService", "GetLocalPlayerTeleportData" | "GetArrivingTeleportGui") => nil,
        ("TeleportService", "GetTeleportSetting") => get_teleport_setting,
        ("TeleportService", "SetTeleportSetting") => set_teleport_setting,
        ("TeleportService", "SetTeleportGui") => set_teleport_gui,
        ("TeleportOptions", "GetTeleportData") => get_teleport_data,
        ("TeleportOptions", "SetTeleportData") => set_teleport_data,
        _ => return None,
    })
}
