use mlua::{
    Lua, MetaMethod, MultiValue, UserData, UserDataFields, UserDataMethods, UserDataRef,
    Value as LuaValue,
};
use rbx_types::SecurityCapabilities;
use rook_reflection::database;

use crate::api::methods::script_context::may_use_capability;
use crate::runtime::ctx::args::{Args, borrow_clone};
use crate::types::err;
use crate::types::members::{Wording, add_unknown};

const ITEMS: &str = "SecurityCapability";

const NOT_HELD_BY_SCRIPTS: [&str; 9] = [
    "Plugin",
    "LocalUser",
    "WritePlayer",
    "RobloxScript",
    "RobloxEngine",
    "InternalTest",
    "PluginOrOpenCloud",
    "Assistant",
    "RemoteCommand",
];

const SERIALIZED_BITS: [(&str, u32); 2] = [("Basic", 20), ("Audio", 21)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LCapabilities(pub SecurityCapabilities);

fn items() -> impl Iterator<Item = (&'static str, u64)> {
    let info = database().enum_by_name(ITEMS);
    info.into_iter()
        .flat_map(|e| e.items.iter())
        .map(|(name, value)| (*name, 1 << value))
}

impl LCapabilities {
    pub(crate) fn to_serialized_bits(self) -> Option<u64> {
        translate(self.0.bits(), |held, serialized| (held, serialized))
    }

    pub(crate) fn from_serialized_bits(bits: u64) -> Option<Self> {
        translate(bits, |held, serialized| (serialized, held)).map(capabilities)
    }
}

fn translate(bits: u64, order: impl Fn(u64, u64) -> (u64, u64)) -> Option<u64> {
    let (mut left, mut out) = (bits, 0);
    for (name, held) in items() {
        let Some((_, position)) = SERIALIZED_BITS.iter().find(|(item, _)| *item == name) else {
            continue;
        };
        let (from, to) = order(held, 1 << position);
        if left & from != 0 {
            left &= !from;
            out |= to;
        }
    }
    (left == 0).then_some(out)
}

fn from_items(lua: &Lua, a: &Args) -> mlua::Result<u64> {
    let mut bits = 0;
    for i in 0..a.len() {
        let item = a.enum_value(lua, i, ITEMS).map_err(|e| err(e.0))?;
        bits |= 1 << item;
    }
    Ok(bits)
}

fn set_or_items(lua: &Lua, args: MultiValue, name: &'static str) -> mlua::Result<u64> {
    let a = Args::new(args, name);
    if let LuaValue::UserData(first) = a.get(0)
        && let Some(set) = borrow_clone::<LCapabilities>(first)
    {
        return Ok(set.0.bits());
    }
    from_items(lua, &a)
}

fn capabilities(bits: u64) -> LCapabilities {
    LCapabilities(SecurityCapabilities::from_bits(bits))
}

impl UserData for LCapabilities {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "SecurityCapabilities");
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("Add", |lua, t, args: MultiValue| {
            Ok(capabilities(t.0.bits() | set_or_items(lua, args, "Add")?))
        });
        m.add_method("Remove", |lua, t, args: MultiValue| {
            Ok(capabilities(
                t.0.bits() & !set_or_items(lua, args, "Remove")?,
            ))
        });
        m.add_method("Contains", |lua, t, args: MultiValue| {
            let wanted = set_or_items(lua, args, "Contains")?;
            Ok(t.0.bits() & wanted == wanted)
        });
        m.add_meta_method(MetaMethod::Eq, |_, t, o: UserDataRef<Self>| Ok(*t == *o));
        m.add_meta_method(MetaMethod::ToString, |_, t, ()| {
            Ok(items()
                .filter(|(_, bit)| t.0.bits() & bit != 0)
                .map(|(name, _)| name)
                .collect::<Vec<_>>()
                .join(" | "))
        });
        add_unknown(m, "SecurityCapabilities", Wording::Quoted);
    }
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let table = lua.create_table()?;
    table.set(
        "new",
        lua.create_function(|lua, args: MultiValue| {
            Ok(capabilities(from_items(lua, &Args::new(args, "new"))?))
        })?,
    )?;
    table.set(
        "fromCurrent",
        lua.create_function(|lua, ()| {
            let all = may_use_capability(lua);
            Ok(capabilities(
                items()
                    .filter(|(name, _)| all || !NOT_HELD_BY_SCRIPTS.contains(name))
                    .fold(0, |bits, (_, bit)| bits | bit),
            ))
        })?,
    )?;
    lua.globals().set("SecurityCapabilities", table)
}
