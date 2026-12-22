//! `SharedTable`: a table-like value shared by reference across scripts
//! in one DataModel (Creator Hub SharedTable, snapshot 2026-12-18).
//!
//! Keys are strings or nonnegative integers below 2^32. Values are
//! booleans, numbers, strings, Vector3s, serializable datatypes, or other
//! SharedTables. Tables share an `Rc<RefCell<...>>` graph, so equality is
//! identity, shallow clones share nested tables, and deep clones copy them
//! once each even through cycles. Rook runs one Luau VM per DataModel, so
//! the atomic operations are atomic by the VM's cooperative scheduling;
//! versions let `update` retry when its callback changes the table.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::hash::{BuildHasher, RandomState};
use std::rc::Rc;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

use mlua::{
    AnyUserData, Lua, MetaMethod, MultiValue, Table, UserData, UserDataFields, UserDataMethods,
    UserDataRef, Value as LuaValue,
};
use rook_types::Value as RookValue;
use rustc_hash::FxHashMap;

use crate::runtime::ctx::args::{Args, type_name};
use crate::runtime::ctx::convert;
use crate::runtime::ctx::{ScriptError, lua_error_message};
use crate::types::enums::LEnumItem;
use crate::types::err;

const FROZEN: &str = "Attempt to modify a frozen SharedTable";
const KEY_LIMIT: f64 = 4_294_967_296.0;
const MAX_UPDATE_ATTEMPTS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum SharedKey {
    String(Vec<u8>),
    Number(u32),
}

impl SharedKey {
    fn to_lua(&self, lua: &Lua) -> mlua::Result<LuaValue> {
        match self {
            Self::String(bytes) => Ok(LuaValue::String(lua.create_string(bytes)?)),
            Self::Number(n) => Ok(LuaValue::Number(f64::from(*n))),
        }
    }

    fn order(a: &Self, b: &Self) -> Ordering {
        match (a, b) {
            (Self::Number(x), Self::Number(y)) => x.cmp(y),
            (Self::Number(_), Self::String(_)) => Ordering::Less,
            (Self::String(_), Self::Number(_)) => Ordering::Greater,
            (Self::String(x), Self::String(y)) => x.cmp(y),
        }
    }
}

#[derive(Clone)]
enum SharedValue {
    Bool(bool),
    Number(f64),
    String(Vec<u8>),
    Vector3(rook_types::Vector3),
    Datatype(RookValue),
    SharedTable(LSharedTable),
}

impl SharedValue {
    fn to_lua(&self, lua: &Lua) -> mlua::Result<LuaValue> {
        match self {
            Self::Bool(b) => Ok(LuaValue::Boolean(*b)),
            Self::Number(n) => Ok(LuaValue::Number(*n)),
            Self::String(bytes) => Ok(LuaValue::String(lua.create_string(bytes)?)),
            Self::Vector3(v) => Ok(LuaValue::Vector(convert::lua_vector(*v))),
            Self::Datatype(v) => convert::to_lua(lua, v, None),
            Self::SharedTable(table) => Ok(LuaValue::UserData(table.push(lua)?)),
        }
    }
}

type SharedTableRef = Rc<RefCell<SharedTableData>>;

/// One SharedTable's contents and mutation epoch.
struct SharedTableData {
    entries: FxHashMap<SharedKey, SharedValue>,
    frozen: bool,
    version: u64,
    id: u64,
}

/// A SharedTable value. Clones share the same underlying table and the
/// same Lua userdata, so `==`, `rawequal` and table keys are by identity.
#[derive(Clone)]
pub(crate) struct LSharedTable(SharedTableRef);

fn next_id() -> u64 {
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);
    NEXT_ID.fetch_add(1, AtomicOrdering::Relaxed)
}

impl LSharedTable {
    pub(crate) fn new_empty() -> Self {
        Self(Rc::new(RefCell::new(SharedTableData {
            entries: FxHashMap::default(),
            frozen: false,
            version: 0,
            id: next_id(),
        })))
    }

    fn printed_id(&self) -> u64 {
        static KEY: LazyLock<RandomState> = LazyLock::new(RandomState::new);
        KEY.hash_one(self.0.borrow().id)
    }

    pub(crate) fn push(&self, lua: &Lua) -> mlua::Result<AnyUserData> {
        let cache: Table = lua.named_registry_value("rook.shared_table_userdata")?;
        let id = self.0.borrow().id;
        if let LuaValue::UserData(existing) = cache.raw_get::<LuaValue>(id)? {
            return Ok(existing);
        }
        let ud = lua.create_userdata(self.clone())?;
        cache.raw_set(id, ud.clone())?;
        Ok(ud)
    }
}

fn key_of(v: &LuaValue) -> mlua::Result<SharedKey> {
    match v {
        LuaValue::String(s) => Ok(SharedKey::String(s.as_bytes().to_vec())),
        LuaValue::Integer(i) if u32::try_from(*i).is_ok() => Ok(SharedKey::Number(*i as u32)),
        LuaValue::Number(n) if n.is_finite() && *n >= 0.0 && *n < KEY_LIMIT && n.fract() == 0.0 => {
            Ok(SharedKey::Number(*n as u32))
        }
        _ => Err(err(format!(
            "invalid SharedTable key of type {}",
            type_name(v)
        ))),
    }
}

fn value_of(_lua: &Lua, value: &LuaValue) -> mlua::Result<SharedValue> {
    Ok(match value {
        LuaValue::Boolean(b) => SharedValue::Bool(*b),
        LuaValue::Integer(i) => SharedValue::Number(*i as f64),
        LuaValue::Number(n) => SharedValue::Number(*n),
        LuaValue::String(s) => SharedValue::String(s.as_bytes().to_vec()),
        LuaValue::Vector(v) => SharedValue::Vector3(convert::from_lua_vector(*v)),
        LuaValue::UserData(ud) => {
            if let Ok(table) = ud.borrow::<LSharedTable>() {
                SharedValue::SharedTable(table.clone())
            } else if let Ok(item) = ud.borrow::<LEnumItem>() {
                SharedValue::Datatype(RookValue::EnumItem {
                    enum_type: item.enum_name().to_owned(),
                    value: item.value,
                })
            } else if let Some(value) = convert::datatype_value(ud) {
                SharedValue::Datatype(value)
            } else {
                return Err(err(format!(
                    "invalid SharedTable value of type {}",
                    type_name(value)
                )));
            }
        }
        _ => {
            return Err(err(format!(
                "invalid SharedTable value of type {}",
                type_name(value)
            )));
        }
    })
}

fn fill_from_table(
    lua: &Lua,
    table: &Table,
    target: &LSharedTable,
    seen: &mut FxHashMap<usize, LSharedTable>,
) -> mlua::Result<()> {
    let mut converted = Vec::new();
    for pair in table.clone().pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair?;
        let key = key_of(&key)?;
        let value = match &value {
            LuaValue::Table(nested) => {
                let pointer = nested.to_pointer() as usize;
                if let Some(existing) = seen.get(&pointer) {
                    SharedValue::SharedTable(existing.clone())
                } else {
                    let child = LSharedTable::new_empty();
                    seen.insert(pointer, child.clone());
                    fill_from_table(lua, nested, &child, seen)?;
                    SharedValue::SharedTable(child)
                }
            }
            _ => value_of(lua, &value)?,
        };
        converted.push((key, value));
    }
    for (key, value) in converted {
        target.0.borrow_mut().entries.insert(key, value);
    }
    Ok(())
}

fn from_table(lua: &Lua, table: &Table) -> mlua::Result<LSharedTable> {
    let root = LSharedTable::new_empty();
    let mut seen = FxHashMap::default();
    seen.insert(table.to_pointer() as usize, root.clone());
    fill_from_table(lua, table, &root, &mut seen)?;
    Ok(root)
}

fn clone_one(
    source: &LSharedTable,
    deep: bool,
    freeze: bool,
    seen: &mut FxHashMap<usize, LSharedTable>,
) -> LSharedTable {
    let pointer = Rc::as_ptr(&source.0) as usize;
    if let Some(existing) = seen.get(&pointer) {
        return existing.clone();
    }
    let clone = LSharedTable::new_empty();
    clone.0.borrow_mut().frozen = freeze;
    seen.insert(pointer, clone.clone());
    let entries: Vec<(SharedKey, SharedValue)> = source
        .0
        .borrow()
        .entries
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    for (key, value) in entries {
        let value = match value {
            SharedValue::SharedTable(nested) if deep => {
                SharedValue::SharedTable(clone_one(&nested, true, freeze, seen))
            }
            other => other,
        };
        clone.0.borrow_mut().entries.insert(key, value);
    }
    clone
}

fn fail(error: ScriptError) -> mlua::Error {
    err(error.0)
}

fn snapshot(table: &LSharedTable) -> Vec<(SharedKey, SharedValue)> {
    let data = table.0.borrow();
    let mut entries: Vec<(SharedKey, SharedValue)> = data
        .entries
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    entries.sort_by(|(a, _), (b, _)| SharedKey::order(a, b));
    entries
}

fn shared_table_new(lua: &Lua, args: MultiValue) -> mlua::Result<AnyUserData> {
    let a = Args::new(args, "new");
    let table = match a.get(0) {
        LuaValue::Nil => LSharedTable::new_empty(),
        LuaValue::Table(table) => from_table(lua, table)?,
        _ => return Err(fail(a.wrong(0, "table"))),
    };
    table.push(lua)
}

fn shared_table_clear(_lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let a = Args::new(args, "clear");
    let table = a.userdata::<LSharedTable>(0, "SharedTable").map_err(fail)?;
    let mut data = table.0.borrow_mut();
    if data.frozen {
        return Err(err(FROZEN));
    }
    data.entries.clear();
    data.version = data.version.wrapping_add(1);
    Ok(())
}

fn shared_table_clone(
    lua: &Lua,
    args: MultiValue,
    name: &'static str,
    freeze: bool,
) -> mlua::Result<AnyUserData> {
    let a = Args::new(args, name);
    let table = a.userdata::<LSharedTable>(0, "SharedTable").map_err(fail)?;
    let deep = a.bool_or(1, false).map_err(fail)?;
    let mut seen = FxHashMap::default();
    let cloned = clone_one(&table, deep, freeze, &mut seen);
    cloned.push(lua)
}

fn shared_table_clone_call(lua: &Lua, args: MultiValue) -> mlua::Result<AnyUserData> {
    shared_table_clone(lua, args, "clone", false)
}

fn shared_table_clone_and_freeze(lua: &Lua, args: MultiValue) -> mlua::Result<AnyUserData> {
    shared_table_clone(lua, args, "cloneAndFreeze", true)
}

fn shared_table_increment(_lua: &Lua, args: MultiValue) -> mlua::Result<f64> {
    let a = Args::new(args, "increment");
    let table = a.userdata::<LSharedTable>(0, "SharedTable").map_err(fail)?;
    let key = key_of(a.get(1))?;
    let delta = a.number(2).map_err(fail)?;
    let mut data = table.0.borrow_mut();
    if data.frozen {
        return Err(err(FROZEN));
    }
    match data.entries.get_mut(&key) {
        Some(SharedValue::Number(value)) => {
            let old = *value;
            *value += delta;
            data.version = data.version.wrapping_add(1);
            Ok(old)
        }
        Some(_) => Err(err("SharedTable value is not a number")),
        None => Err(err("SharedTable key not found")),
    }
}

fn shared_table_is_frozen(_lua: &Lua, args: MultiValue) -> mlua::Result<bool> {
    let a = Args::new(args, "isFrozen");
    let table = a.userdata::<LSharedTable>(0, "SharedTable").map_err(fail)?;
    Ok(table.0.borrow().frozen)
}

fn shared_table_size(_lua: &Lua, args: MultiValue) -> mlua::Result<f64> {
    let a = Args::new(args, "size");
    let table = a.userdata::<LSharedTable>(0, "SharedTable").map_err(fail)?;
    Ok(table.0.borrow().entries.len() as f64)
}

fn shared_table_update(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let a = Args::new(args, "update");
    let table = a.userdata::<LSharedTable>(0, "SharedTable").map_err(fail)?;
    let key = key_of(a.get(1))?;
    let transform = match a.get(2) {
        LuaValue::Function(function) => function.clone(),
        LuaValue::Nil => return Err(fail(a.missing(2))),
        _ => return Err(fail(a.wrong(2, "function"))),
    };
    for _ in 0..MAX_UPDATE_ATTEMPTS {
        let (version, current) = {
            let data = table.0.borrow();
            if data.frozen {
                return Err(err(FROZEN));
            }
            (data.version, data.entries.get(&key).cloned())
        };
        let current = match current {
            Some(value) => value.to_lua(lua)?,
            None => LuaValue::Nil,
        };
        let produced = transform
            .call::<LuaValue>(current)
            .map_err(|error| err(lua_error_message(&error)))?;
        if produced.is_nil() {
            let mut data = table.0.borrow_mut();
            if data.frozen {
                return Err(err(FROZEN));
            }
            if data.version != version {
                continue;
            }
            data.entries.remove(&key);
            data.version = data.version.wrapping_add(1);
            return Ok(());
        }
        let replacement = value_of(lua, &produced)?;
        let mut data = table.0.borrow_mut();
        if data.frozen {
            return Err(err(FROZEN));
        }
        if data.version != version {
            continue;
        }
        data.entries.insert(key, replacement);
        data.version = data.version.wrapping_add(1);
        return Ok(());
    }
    Err(err("SharedTable update did not settle"))
}

impl UserData for LSharedTable {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "SharedTable");
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(MetaMethod::Eq, |_, t, other: UserDataRef<Self>| {
            Ok(Rc::ptr_eq(&t.0, &other.0))
        });
        m.add_meta_method(MetaMethod::ToString, |_, t, ()| {
            Ok(format!("SharedTable: 0x{:016x}", t.printed_id()))
        });
        m.add_meta_method(MetaMethod::Index, |lua, t, key: LuaValue| {
            let key = key_of(&key)?;
            let value = t.0.borrow().entries.get(&key).cloned();
            match value {
                Some(value) => value.to_lua(lua),
                None => Ok(LuaValue::Nil),
            }
        });
        m.add_meta_method(
            MetaMethod::NewIndex,
            |lua, t, (key, value): (LuaValue, LuaValue)| {
                let key = key_of(&key)?;
                let replacement = if value.is_nil() {
                    None
                } else {
                    Some(value_of(lua, &value)?)
                };
                let mut data = t.0.borrow_mut();
                if data.frozen {
                    return Err(err(FROZEN));
                }
                match replacement {
                    Some(value) => {
                        data.entries.insert(key, value);
                    }
                    None => {
                        data.entries.remove(&key);
                    }
                }
                data.version = data.version.wrapping_add(1);
                Ok(())
            },
        );
        m.add_meta_method(MetaMethod::Iter, |lua, t, ()| {
            let entries = snapshot(t);
            let index = std::cell::Cell::new(0usize);
            let next = lua.create_function(move |lua, _: MultiValue| {
                let at = index.get();
                let Some((key, value)) = entries.get(at) else {
                    return Ok((LuaValue::Nil, LuaValue::Nil));
                };
                index.set(at + 1);
                Ok((key.to_lua(lua)?, value.to_lua(lua)?))
            })?;
            Ok((next, LuaValue::Nil, LuaValue::Nil))
        });
    }
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let cache = lua.create_table()?;
    let weak = lua.create_table()?;
    weak.set("__mode", "v")?;
    cache.set_metatable(Some(weak))?;
    lua.set_named_registry_value("rook.shared_table_userdata", cache)?;

    let shared = lua.create_table()?;
    shared.set("new", lua.create_function(shared_table_new)?)?;
    shared.set("clear", lua.create_function(shared_table_clear)?)?;
    shared.set("clone", lua.create_function(shared_table_clone_call)?)?;
    shared.set(
        "cloneAndFreeze",
        lua.create_function(shared_table_clone_and_freeze)?,
    )?;
    shared.set("increment", lua.create_function(shared_table_increment)?)?;
    shared.set("isFrozen", lua.create_function(shared_table_is_frozen)?)?;
    shared.set("size", lua.create_function(shared_table_size)?)?;
    shared.set("update", lua.create_function(shared_table_update)?)?;
    lua.globals().set("SharedTable", shared)
}
