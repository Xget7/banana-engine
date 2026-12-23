//! TeleportService and TeleportOptions. Rook runs one place and nobody
//! arrives in it by teleport, so what a player arrived with is always
//! nothing. A TeleportOptions instance only keeps the data a script gives
//! it, and reads it back; TeleportService keeps its settings and the loading
//! GUI set for a next teleport per DataModel. Nothing here teleports or
//! contacts Roblox.

use std::ffi::c_void;

use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;

use crate::api::instance::{LuaInstance, key_of};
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
    let copy = local_value(lua, &stored, &mut CopyBudget::default())?;
    Outcome::ret(lua, copy)
}

/// SetTeleportData keeps a copy of the value, so later changes to the
/// table a script passed don't reach it (measured in Studio, 2026-12-20).
/// The argument is required: an explicit nil is `Argument 1 missing or nil`
/// and keeps the data already stored. What GetTeleportData hands back is
/// copied too, so one instance's data can't be reached from another.
fn set_teleport_data(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if matches!(a.get(0), LuaValue::Nil) {
        return Err(a.missing(0));
    }
    let copy = local_value(lua, a.get(0), &mut CopyBudget::default())?;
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
    let copy = local_value(lua, &stored, &mut CopyBudget::default())?;
    Outcome::ret(lua, copy)
}

/// SetTeleportSetting keeps a copy under the key, replacing an earlier
/// value. Studio refuses nil and keeps only the array part of a mixed
/// table, as for TeleportOptions.
fn set_teleport_setting(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let setting = a.string(0)?;
    if a.get(1).is_nil() {
        return Err(a.missing(1));
    }
    let copy = local_value(lua, a.get(1), &mut CopyBudget::default())?;
    let all = settings_table(lua).map_err(|e| cast(&e))?;
    all.raw_set(setting, copy).map_err(|e| cast(&e))?;
    Outcome::ret(lua, ())
}

/// SetTeleportGui keeps the loading GUI for the next teleport, replacing
/// the one set before (creator-docs TeleportService:SetTeleportGui). It
/// neither reparents the GUI nor makes it an arriving one: no teleport
/// happens in Rook, so GetArrivingTeleportGui stays nil.
fn set_teleport_gui(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let gui = match a.len() {
        0 => return Err(a.missing(0)),
        _ => a.object(0)?,
    };
    let pending = lua.create_table().map_err(|e| cast(&e))?;
    if let Some(gui) = gui {
        pending.raw_set(key_of(gui), true).map_err(|e| cast(&e))?;
    }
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

/// Which table keys a copy accepts.
#[derive(Clone, Copy, PartialEq)]
enum Keys {
    Local,
    /// Array or dictionary keys, not both: what crosses a teleport.
    Unmixed,
}

/// What teleport data may hold to cross a server boundary (creator-docs
/// TeleportOptions:SetTeleportData, "Allowed data types"): primitives, value
/// types, Enum items, and tables without mixed keys holding only those.
/// Instances and other engine state, functions and threads can't cross.
fn teleport_value(lua: &Lua, value: &LuaValue, within: &mut CopyBudget) -> ApiResult<LuaValue> {
    copied_value(lua, value, within, Keys::Unmixed)
}

/// What a local TeleportOptions keeps: any Variant a script passes, with
/// mixed-key tables keeping only their array keys. Studio (2026-12-20)
/// accepted functions and Instances and dropped named fields from mixed
/// tables. Copies stay bounded and cyclic data is still refused. What a
/// teleport would carry is the narrower teleport_value set.
fn local_value(lua: &Lua, value: &LuaValue, within: &mut CopyBudget) -> ApiResult<LuaValue> {
    copied_value(lua, value, within, Keys::Local)
}

fn copied_value(
    lua: &Lua,
    value: &LuaValue,
    within: &mut CopyBudget,
    keys: Keys,
) -> ApiResult<LuaValue> {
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
        LuaValue::Function(_) if keys == Keys::Local => value.clone(),
        LuaValue::UserData(ud) => {
            if ud.is::<LEnumItem>()
                || datatype_value(ud).is_some()
                || (keys == Keys::Local && ud.is::<LuaInstance>())
            {
                value.clone()
            } else {
                return Err(unsupported(value));
            }
        }
        LuaValue::Table(table) => LuaValue::Table(copied_table(lua, table, within, keys)?),
        _ => return Err(unsupported(value)),
    })
}

fn unsupported(value: &LuaValue) -> ScriptError {
    ScriptError(format!("Teleport data cannot contain {}", type_name(value)))
}

fn copied_table(lua: &Lua, table: &Table, within: &mut CopyBudget, keys: Keys) -> ApiResult<Table> {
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
    let mut pairs = Vec::new();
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
        pairs.push((key, value));
    }
    if keys == Keys::Local && !table.raw_get::<LuaValue>(1).map_err(|e| cast(&e))?.is_nil() {
        for index in 1..=pairs.len() {
            let value = table.raw_get::<LuaValue>(index).map_err(|e| cast(&e))?;
            if value.is_nil() {
                break;
            }
            let value = copied_value(lua, &value, within, keys)?;
            copy.raw_set(index, value).map_err(|e| cast(&e))?;
        }
        within.ancestors.pop();
        return Ok(copy);
    }
    for (key, value) in pairs {
        let key =
            if keys == Keys::Local {
                LuaValue::String(lua.coerce_string(key).map_err(|e| cast(&e))?.ok_or_else(
                    || {
                        ScriptError(
                            "Teleport data dictionary keys must be strings or numbers".into(),
                        )
                    },
                )?)
            } else {
                copied_value(lua, &key, within, keys)?
            };
        let value = copied_value(lua, &value, within, keys)?;
        copy.raw_set(key, value).map_err(|e| cast(&e))?;
    }
    within.ancestors.pop();
    if keys == Keys::Unmixed && array && dictionary {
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
