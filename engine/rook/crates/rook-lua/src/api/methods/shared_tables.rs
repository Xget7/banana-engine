//! `SharedTableRegistry`: a per-DataModel registry of named SharedTables.
//!
//! Names map to SharedTable identities, so `GetSharedTable` returns the
//! same table every time for a registered name and creates and registers
//! an empty one when absent. `SetSharedTable(name, nil)` unregisters the
//! name without changing tables scripts already hold. State lives in this
//! Lua state's registry, so server and client DataModels stay isolated.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{AnyUserData, Lua, UserData};
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};
use crate::types::LSharedTable;

#[derive(Default)]
struct Registry {
    tables: FxHashMap<String, LSharedTable>,
}

#[derive(Clone)]
struct RegistryHandle(Rc<RefCell<Registry>>);

impl UserData for RegistryHandle {}

fn state(lua: &Lua) -> mlua::Result<RegistryHandle> {
    if let Some(ud) = lua.named_registry_value::<Option<AnyUserData>>("rook.shared_tables")?
        && let Ok(handle) = ud.borrow::<RegistryHandle>()
    {
        return Ok(handle.clone());
    }
    let handle = RegistryHandle(Rc::new(RefCell::new(Registry::default())));
    let ud = lua.create_userdata(handle.clone())?;
    lua.set_named_registry_value("rook.shared_tables", ud)?;
    Ok(handle)
}

fn get_shared_table(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let handle = state(lua)?;
    let table = {
        let mut registry = handle.0.borrow_mut();
        if let Some(existing) = registry.tables.get(&name) {
            existing.clone()
        } else {
            let table = LSharedTable::new_empty();
            registry.tables.insert(name, table.clone());
            table
        }
    };
    let ud = table.push(lua)?;
    Outcome::ret(lua, ud)
}

fn set_shared_table(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let table = a.opt_userdata::<LSharedTable>(1, "SharedTable")?;
    let handle = state(lua)?;
    {
        let mut registry = handle.0.borrow_mut();
        match table {
            Some(table) => {
                registry.tables.insert(name, table);
            }
            None => {
                registry.tables.remove(&name);
            }
        }
    }
    Outcome::ret(lua, ())
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("SharedTableRegistry", "GetSharedTable") => get_shared_table,
        ("SharedTableRegistry", "SetSharedTable") => set_shared_table,
        _ => return None,
    })
}
